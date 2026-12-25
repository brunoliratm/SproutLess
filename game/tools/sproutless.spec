# The executable was already stripped as part of the Cargo release profile.
%global debug_package %{nil}
%global _build_id_links none
%global __brp_strip %{nil}
%global __brp_strip_comment_note %{nil}

Name:           sproutless
Version:        %{game_version}
Release:        1
Summary:        Sproutless, a first-person shooter with plants and zombies
License:        LicenseRef-Sproutless
URL:            https://github.com/brunoliratm/SproutLess
ExclusiveArch:  x86_64
Requires:       libGL.so.1()(64bit)
Recommends:     /usr/bin/curl

%description
Play solo or with friends on a local network. Includes 30 characters,
six modes and 12 maps. Requires OpenGL 3.3 or newer.

%install
mkdir -p "%{buildroot}"
cp -a "$SPROUTLESS_PAYLOAD/usr" "%{buildroot}/"

%files
%{_bindir}/broto-bravo
%{_bindir}/sproutless
%{_datadir}/applications/broto-bravo.desktop
%{_datadir}/icons/hicolor/256x256/apps/broto-bravo.png
%{_datadir}/icons/hicolor/scalable/apps/broto-bravo.svg
%{_datadir}/doc/broto-bravo
