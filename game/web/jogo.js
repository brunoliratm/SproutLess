import {AudioPlayer} from './audio.js';

const files = __GAME_FILES__;
const $ = id => document.getElementById(id);
const canvas = $('game'), splash = $('splash'), hint = $('aim-help');
const player = new AudioPlayer();
const ui = globalThis.sproutUI;
let app, stopped = false, busy = true, last = 0, loaded = false;
let pending=null, drag=null, hintTimer, pauseWhenReady=false;
// Direct video playback also works from file://, without copying frames to WebGL.
const clip = $('mode-video');
let preview;
function positionClip() {
    if (!preview) return;
    const {x,y,w,h}=preview, box=canvas.getBoundingClientRect();
    Object.assign(clip.style, {
        left:box.left+x*box.width+'px', top:box.top+y*box.height+'px',
        width:w*box.width+'px', height:h*box.height+'px'
    });
}
function playClip() {
    if (!preview || preview.paused || document.hidden) clip.pause();
    else {
        const requested=preview;
        clip.play().catch(()=>{
            // A late rejection from a previous clip must not pause the next one.
            if (requested===preview && !stopped && !document.hidden) app.clip_blocked();
        });
    }
}
globalThis.sproutModeClip = (id,x,y,w,h,paused)=>{
    if (!id) {
        preview=undefined;
        clip.hidden=true;
        clip.pause();
        clip.removeAttribute('src');
        clip.removeAttribute('poster');
        clip.load();
        return;
    }
    const old=preview;
    if (old && old.id===id && old.paused===paused && old.x===x && old.y===y && old.w===w && old.h===h) return;
    preview={id,x,y,w,h,paused};
    if (old?.id!==id) {
        clip.pause();
        clip.poster='dados/modo-'+id+'.jpg';
        clip.src='dados/modo-'+id+'.webm';
        clip.hidden=false;
    }
    positionClip();
    playClip();
};
window.addEventListener('resize',positionClip);

// The message key remains stable even if the language changes during load.
// Internal errors stay in the console; the visible message is always local.
class PreviewError extends Error {
    constructor(key, diagnostic=key, path='') {
        super(ui.tr(diagnostic)+(path?' '+path:''));
        this.key=key;
    }
}
function syncLanguage() {
    if (typeof app?.language === 'function') ui.sync(app.language());
}
const bytes = text => {
    if (Uint8Array.fromBase64) return Uint8Array.fromBase64(text);
    const raw = atob(text), out = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
    return out;
};

// Classic script chunks also work when index.html is opened from disk.
// Only the exact assets selected by the engine and listed at build time load.
const callbacks = new WeakMap();
globalThis.sproutData = data => callbacks.get(document.currentScript)?.(data);
async function load(path) {
    const entry = files[path];
    if (!entry) throw new PreviewError('files','missingResource',path);
    const [url, length, integrity] = entry;
    const data = await new Promise((resolve, reject) => {
        const script = document.createElement('script');
        const fail = () => reject(new PreviewError('files','openFile',path));
        if (location.protocol !== 'file:') script.integrity = integrity;
        callbacks.set(script, resolve);
        script.onload = script.onerror = () => {
            callbacks.delete(script);
            script.remove();
            fail(); // Ignored if the chunk already delivered its data.
        };
        // A returning player may still have the previous release in the HTTP cache.
        // Share unchanged models with the showcase and refresh only changed chunks.
        script.src = location.protocol === 'file:' ? url :
            url + '?v=' + encodeURIComponent(integrity.slice(7, 19));
        document.head.append(script);
    });
    const result = bytes(data);
    if (result.length !== length) throw new PreviewError('files','incompleteFile',path);
    return result;
}


async function resources(paths, from, to) {
    busy = true;
    let seen = 0, index = 0;
    const total = paths.reduce((sum, key) => sum + (files[key]?.[1] || 0), 0);
    const scene = paths.some(id => id.startsWith('stage/'));
    const label = paths.includes('assets/cover.bin') ? 'terrain' :
        scene ? 'scenery' : paths.length === 1 ? 'character' : 'team';
    const show = () => {
        if (stopped) return;
        splash.hidden = false;
        splash.classList.toggle('game', loaded);
        ui.status(loaded ? 'loading' : 'opening');
    };
    ui.progress(from,label);
    const delay = setTimeout(show, loaded ? 220 : 0);
    // Downloads may last much longer than the stereo playback queue.
    // The rendering loop is paused here but the mixer can keep running.
    const pump = setInterval(() => {
        if (stopped || document.hidden) return;
        try { player.pump(app); } catch (err) { failure(err); }
    }, 22);
    try {
        // Keep parallel transfers and the transient decoded buffers bounded.
        const next = async () => {
            while (index < paths.length) {
                const key = paths[index++];
                const data = await load(key);
                if (stopped) return;
                app.supply(key, data);
                seen += data.length;
                ui.progress(from + seen / total * (to-from), label);
            }
        };
        await Promise.all([next(),next()]);
    } finally { clearTimeout(delay); clearInterval(pump); }
}

function stop() {
    stopped = busy = true;
    if (preview) globalThis.sproutModeClip('');
    try { app?.save(); } catch { /* A failed module may be unusable. */ }
    player.close();
    if (document.pointerLockElement) document.exitPointerLock();
    hint.hidden = true;
}

function leavePreview() {
    stop();
    // Use only the project's own routes, even on direct visits with no history.
    // A standalone copy has no parent site, so reuse its title screen.
    const folder=new URL('./',location.href);
    if (folder.pathname.endsWith('/jogar/')) {
        location.replace(new URL(location.protocol==='file:'?'../index.html':'../',folder));
        return;
    }
    if (folder.pathname.endsWith('/Navegador/')) {
        // Local file links don't reliably set document.referrer. Only accept
        // fixed entry points, never a redirect URL provided by the visitor.
        const entry = {
            '#site': '../Site/index.html',
            '#proposta': '../Site/proposta.html',
            '#galerias': '../Galerias/index.html',
        }[location.hash];
        if (entry) {
            location.replace(new URL(entry,folder));
            return;
        }
    }
    if (document.fullscreenElement) document.exitFullscreen().catch(()=>{});
    canvas.hidden=true;
    splash.hidden=false;
    ui.finish();
}

function failure(err) {
    if (stopped) return;
    stop();
    splash.hidden = false;
    ui.error(err instanceof PreviewError ? err.key : 'webgl');
    console.error(err);
}

function resize(gl) {
    const max = Math.min(gl.getParameter(gl.MAX_RENDERBUFFER_SIZE), gl.getParameter(gl.MAX_TEXTURE_SIZE));
    function adjust() {
        const w=canvas.clientWidth, h=canvas.clientHeight;
        if(!w || !h)return;
        // Render the UI at device resolution up to UHD. The match scales its
        // own 3D buffer, so the reticle and labels stay sharp under load.
        const scale = Math.min(devicePixelRatio || 1, max/w, max/h, Math.sqrt((3840*2160)/(w*h)));
        const width = Math.round(w*scale), height = Math.round(h*scale);
        if (canvas.width !== width) canvas.width=width;
        if (canvas.height !== height) canvas.height=height;
    }
    new ResizeObserver(adjust).observe(canvas);
    window.addEventListener("resize", adjust);
    adjust();
}

// Pointer lock is optional in embedded views. Loading::Start already counts
// as playing, even though Rust still needs required() to create the match.
const locked = () => document.pointerLockElement===canvas;
function capture() {
    busy=true; // Don't send more input to the setup menu before its first match frame.
    if (!canvas.requestPointerLock || locked()) return;
    const request={until:performance.now()+900};
    pending=request;
    const declined=()=>{if(pending===request)pending=null;};
    try {
        canvas.requestPointerLock()?.catch(declined);
    } catch { declined(); }
}

function reconcile() {
    if (stopped) return;
    const playing=app.playing();
    if (!playing || locked() || (pending && performance.now()>=pending.until)) pending=null;
    if (!playing && locked()) document.exitPointerLock();
    const mode=!playing?'menu':locked()?'locked':pending||busy?'waiting':'drag';
    if (canvas.dataset.aim===mode) return;
    canvas.dataset.aim=mode;
    drag=null;
    clearTimeout(hintTimer);
    hint.hidden=mode!=='drag';
    if (!hint.hidden) hintTimer=setTimeout(()=>{hint.hidden=true;},5500);
}

function pause() {
    // A blur during the first asset transfer precedes the Rust Play page.
    // Defer the pause to the point where focus_lost can actually pause it.
    if (busy && app.playing()) pauseWhenReady=true;
    pending=null;
    drag=null;
    app.blur();
    last=0;
    reconcile();
}

function gesture(action) {
    if (stopped || !loaded || busy) return;
    player.resume();
    const before=app.playing(), full=app.fullscreen();
    action();
    if (app.done()) {
        leavePreview();
        return;
    }
    syncLanguage();
    if (app.fullscreen()!==full) {
        try {
            (app.fullscreen()?document.documentElement.requestFullscreen():document.exitFullscreen())
                .catch(()=>app.screen_changed(!!document.fullscreenElement));
        } catch { app.screen_changed(!!document.fullscreenElement); }
    }
    if (!before && app.playing()) capture();
    reconcile();
}

function listen() {
    const point = e => {
        const rect=canvas.getBoundingClientRect();
        return [(e.clientX-rect.left)/rect.width,(e.clientY-rect.top)/rect.height];
    };
    document.addEventListener('pointerlockchange',()=>{
        if (stopped) return;
        if (locked() && app.playing()) canvas.focus();
        // Only losing an acquired lock is an implicit pause. Rejection at
        // startup and the browser's own Esc must not enter a retry loop.
        if (!locked() && canvas.dataset.aim==='locked' && app.playing()) pause();
        else reconcile();
    });
    document.addEventListener('pointerlockerror',()=>{pending=null;reconcile();});
    document.addEventListener('fullscreenchange',()=>app.screen_changed(!!document.fullscreenElement));
    canvas.oncontextmenu=e=>e.preventDefault();
    // Recover individual releases that happened outside the browser, even
    // if another button is still held (for example, while aiming).
    function releaseMissing(e) {
        if (!drag) return;
        const released=drag.buttons & ~e.buttons;
        if (released&1) app.button(0,false,...point(e));
        if (released&2) app.button(2,false,...point(e));
        if (released&4) app.button(1,false,...point(e));
        drag.buttons &= e.buttons;
        if (!drag.buttons) drag=null;
    }
    canvas.onmousedown=e=>{
        if (e.button>2) return;
        e.preventDefault();
        canvas.focus();
        gesture(()=>{
            if (canvas.dataset.aim==='drag') {
                releaseMissing(e);
                drag={buttons:e.buttons&7,x:e.clientX,y:e.clientY,scale:Math.max(1,1560/canvas.clientWidth)};
            }
            app.button(e.button,true,...point(e),e.detail);
        });
    };
    window.addEventListener('mouseup', e=>{
        if (stopped) return;
        if (drag) releaseMissing(e);
        else if (e.button<=2) app.button(e.button,false,...point(e));
    });
    window.addEventListener('mousemove', e=>{
        if (stopped || busy) return;
        if (drag && canvas.dataset.aim==='drag') {
            releaseMissing(e);
            if (!drag) return;
            const dx=e.clientX-drag.x, dy=e.clientY-drag.y;
            drag.x=e.clientX;
            drag.y=e.clientY;
            app.motion(...point(e),Math.round(dx*drag.scale),Math.round(dy*drag.scale));
        } else if (e.target===canvas && (!app.playing() || locked())) {
            app.motion(...point(e),e.movementX,e.movementY);
        }
    });
    window.addEventListener('keydown', e=>{
        if (stopped || e.metaKey || e.code==='F5' || e.code==='F12' || (e.ctrlKey && e.code==='KeyR')) return;
        if (e.ctrlKey && !app.playing() && !e.code.startsWith('Control')) return;
        if (e.target===document.activeElement && e.target.tagName==='BUTTON') return;
        if (e.altKey && e.code!=='Enter' && !e.code.startsWith('Alt')) return;
        e.preventDefault();
        if (!e.repeat) gesture(()=>app.key(e.code,true,e.altKey,e.shiftKey));
    });
    window.addEventListener('keyup', e=>{
        // A held preview key may be released while a new character is loading.
        if (!stopped) app.key(e.code,false,e.altKey,e.shiftKey);
    });
    function blur() {
        if (stopped) return;
        pause();
        player.suspend();
    }
    window.addEventListener('blur', blur);
    document.addEventListener('visibilitychange',()=>{
        playClip();
        if (document.hidden) blur();
        else if (!stopped) player.resume();
    });
    window.addEventListener('focus',()=>{ if (!stopped) player.resume(); });
    window.addEventListener('pagehide', ()=>{if(!stopped) {app.save();player.suspend();}});
}

async function tick(now) {
    if (stopped) return;
    try {
        if (!document.hidden) {
            // Load the selected arena even if the host rejects or ignores
            // the mouse request. Never count a permission delay as play time.
            let paths=app.required();
            let from=loaded?0:85;
            const loading=paths.length>0;
            while (paths.length) {
                const to=paths.includes('assets/cover.bin') ? 22 : 100;
                await resources(paths,from,to);
                if (stopped) return;
                from=to;
                paths=app.required();
            }
            if (loading) last=0;
            if (pauseWhenReady) {
                pauseWhenReady=false;
                app.blur();
            }
            reconcile();
            if (!document.hidden && !pending) {
                app.frame(canvas.width,canvas.height,last?Math.max(0,now-last)/1000:1/60);
                syncLanguage();
                loaded=true;
                last=loading?performance.now():now;
                splash.hidden=true;
                busy=false;
            } else { last=0; }
            player.pump(app);
            reconcile();
        }
        requestAnimationFrame(tick);
    } catch(err) {failure(err);}
}

async function boot() {
    if (typeof WebAssembly === 'undefined') throw new PreviewError('wasm');
    canvas.addEventListener('webglcontextlost',e=>{
        e.preventDefault();
        failure(new PreviewError('contextLost'));
    });
    // The world and first-person passes own their depth buffers. Only the
    // final full-screen composite and the UI draw to the canvas.
    const gl = canvas.getContext('webgl2',{alpha:false,antialias:false,depth:false,powerPreference:'high-performance'});
    if (!gl) throw new PreviewError('acceleration');
    resize(gl);
    if (typeof wasm_bindgen !== 'function') throw new PreviewError('files','openFile','dados/motor.js');
    ui.progress(5,'download');
    const module_or_path=await load('game.wasm');
    ui.progress(54,'start');
    await wasm_bindgen({module_or_path});
    ui.progress(85,'graphics');
    await new Promise(requestAnimationFrame);
    app=new wasm_bindgen.Sproutless(gl,player.rate);
    syncLanguage();
    listen();
    canvas.focus();
    requestAnimationFrame(tick);
}

boot().catch(failure);
