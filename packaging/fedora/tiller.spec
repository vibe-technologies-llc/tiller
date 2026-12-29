Name:           tiller
Version:        0.1.0
Release:        1%{?dist}
Summary:        Controls Klipper printers
License:        AGPL-3.0-only AND OFL-1.1
Source0:        %{name}-%{version}.tar.gz
ExclusiveArch:  x86_64 aarch64

%global debug_package %{nil}

BuildRequires:  cargo
BuildRequires:  clang
BuildRequires:  fontconfig-devel
BuildRequires:  freetype-devel
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  libxcb-devel
BuildRequires:  libxkbcommon-devel
BuildRequires:  libxkbcommon-x11-devel
BuildRequires:  lld
BuildRequires:  pkgconf-pkg-config
BuildRequires:  rust
BuildRequires:  rust-std-static-wasm32-unknown-unknown
BuildRequires:  systemd-rpm-macros
BuildRequires:  vulkan-loader-devel
BuildRequires:  wayland-devel

Requires:       libglvnd-egl
Requires:       libwayland-client
Requires:       libwayland-egl
Requires:       vulkan-loader
Recommends:     mesa-vulkan-drivers

%description
The native desktop app for printers that speak the Moonraker API.

%package -n tiller-server
Summary:        Serves a Klipper printer to every tiller app
Recommends:     /usr/bin/ffmpeg
Recommends:     /usr/bin/git
Recommends:     polkit

%description -n tiller-server
tillerd runs beside Klipper, speaks the Moonraker API and serves the website.

%prep
%autosetup

%build
packaging/build.sh

%install
packaging/install.sh server %{buildroot} %{_licensedir}/tiller-server
packaging/install.sh desktop %{buildroot} %{_licensedir}/tiller

%preun -n tiller-server
if [ $1 -eq 0 ] && [ -d /run/systemd/system ]; then
    systemctl stop 'tillerd@*.service' >/dev/null || :
fi

%files
%dir %{_licensedir}/tiller
%license %{_licensedir}/tiller/*
%{_bindir}/tiller
%{_datadir}/applications/tiller.desktop
%{_datadir}/icons/hicolor/scalable/apps/tiller.svg

%files -n tiller-server
%dir %{_licensedir}/tiller-server
%license %{_licensedir}/tiller-server/*
%{_bindir}/tillerd
%{_unitdir}/tillerd@.service
%{_sysusersdir}/tiller-server.conf
%{_datadir}/polkit-1/rules.d/tillerd.rules
%{_datadir}/tiller/
%dir %{_sysconfdir}/tiller
%config(noreplace) %{_sysconfdir}/tiller/tiller.toml

%changelog
* Wed Dec 23 2026 Tiller - 0.1.0-1
- First packages
