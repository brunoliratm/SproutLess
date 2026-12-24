use super::local_ip;
use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    os::windows::io::{AsRawSocket, FromRawSocket},
    ptr,
    sync::OnceLock,
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::{FreeMibTable, GetBestInterface, GetUnicastIpAddressTable},
    Networking::WinSock::{
        connect, select, IpDadStatePreferred, WSAGetLastError, WSASocketW, WSAStartup, AF_INET,
        FD_SET, INVALID_SOCKET, IPPROTO_TCP, SOCKADDR_IN, SOCK_STREAM, TIMEVAL, WSADATA,
        WSAEWOULDBLOCK, WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED,
    },
    Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG},
};

pub(super) fn lan_ip() -> Ipv4Addr {
    let mut preferred = 0;
    // Um destino reservado para documentação identifica a rota padrão sem
    // enviar pacotes ou depender de acesso à internet.
    let destination = u32::from_ne_bytes([192, 0, 2, 1]);
    // Safety: o índice de saída é válido.
    let has_route = unsafe { GetBestInterface(destination, &mut preferred) } == 0;
    let mut table = ptr::null_mut();
    // Safety: em caso de sucesso, a tabela IPv4 pertence ao chamador até FreeMibTable.
    if unsafe { GetUnicastIpAddressTable(AF_INET, &mut table) } != 0 {
        return Ipv4Addr::LOCALHOST;
    }
    // Safety: a tabela de tamanho variável contém NumEntries linhas consecutivas.
    let rows = unsafe {
        std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
    };
    let mut best = (0, Ipv4Addr::LOCALHOST);
    for row in rows {
        if row.SkipAsSource || row.DadState != IpDadStatePreferred {
            continue;
        }
        // Safety: AF_INET garante endereços IPv4 em ordem de rede.
        let ip = Ipv4Addr::from(unsafe { row.Address.Ipv4.sin_addr.S_un.S_addr }.to_ne_bytes());
        if !local_ip(ip) || ip.is_loopback() {
            continue;
        }
        let mut score = if ip.is_private() { 2 } else { 1 };
        if has_route && row.InterfaceIndex == preferred {
            score += 2;
        }
        if score > best.0 {
            best = (score, ip);
        }
    }
    // Safety: todas as leituras terminaram e a API alocou esta tabela.
    unsafe { FreeMibTable(table.cast()) };
    best.1
}

pub(super) fn random_bytes(bytes: &mut [u8; 8]) -> Result<(), String> {
    // Safety: o gerador do sistema dispensa um handle e preenche o buffer recebido.
    let status = unsafe {
        BCryptGenRandom(
            ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(format!(
            "Não foi possível gerar o código de convite: {status:#x}"
        ));
    }
    Ok(())
}

fn socket_error() -> io::Error {
    // Safety: consulta o último erro do Winsock nesta thread.
    io::Error::from_raw_os_error(unsafe { WSAGetLastError() })
}

pub(super) fn start_connect(address: SocketAddrV4) -> io::Result<TcpStream> {
    // O convidado pode iniciar a rede antes da primeira chamada à std::net.
    // Inicializamos o Winsock uma vez para toda a vida do processo.
    static STARTUP: OnceLock<i32> = OnceLock::new();
    // Safety: o buffer de saída recebe os parâmetros da versão 2.2.
    let status = *STARTUP.get_or_init(|| unsafe { WSAStartup(0x0202, &mut WSADATA::default()) });
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status));
    }
    // Safety: criamos um novo socket TCP exclusivo com o provedor padrão.
    let socket = unsafe {
        WSASocketW(
            AF_INET.into(),
            SOCK_STREAM,
            IPPROTO_TCP,
            ptr::null(),
            0,
            WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
        )
    };
    if socket == INVALID_SOCKET {
        return Err(socket_error());
    }
    // Safety: o stream assume a posse e fecha o socket inclusive em caso de erro.
    let stream = unsafe { TcpStream::from_raw_socket(socket as _) };
    stream.set_nonblocking(true)?;
    let mut destination = SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: address.port().to_be(),
        ..Default::default()
    };
    destination.sin_addr.S_un.S_addr = u32::from_ne_bytes(address.ip().octets());
    // Safety: destination é um sockaddr IPv4 válido e o stream mantém o socket aberto.
    let result = unsafe {
        connect(
            socket,
            ptr::from_ref(&destination).cast(),
            std::mem::size_of_val(&destination) as i32,
        )
    };
    if result < 0 {
        let error = socket_error();
        if error.raw_os_error() != Some(WSAEWOULDBLOCK) {
            return Err(error);
        }
    }
    Ok(stream)
}

pub(super) fn connect_ready(stream: &TcpStream) -> io::Result<bool> {
    let mut writable = FD_SET::default();
    writable.fd_count = 1;
    writable.fd_array[0] = stream.as_raw_socket() as _;
    let mut failed = writable;
    // Safety: os dois conjuntos contêm o socket do stream. O timeout zero só
    // consulta o estado. Winsock indica falhas de conexão em exceptfds.
    let ready = unsafe {
        select(
            0,
            ptr::null_mut(),
            &mut writable,
            &mut failed,
            &TIMEVAL::default(),
        )
    };
    if ready < 0 {
        return Err(socket_error());
    }
    if ready == 0 {
        return Ok(false);
    }
    if let Some(error) = stream.take_error()? {
        return Err(error);
    }
    if failed.fd_count != 0 {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    Ok(true)
}
