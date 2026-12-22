# Cargo supplies lunita_version. All formats use the same stripped binary.
%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}
Name: lunita-studio
Version: %{lunita_version}
Release: 1
Summary: Desktop editor for writing and organizing stories
Summary(es): Editor de escritorio para organizar y escribir historias
License: LicenseRef-Lunita-Studio
URL: https://github.com/tuysh/Lunita-Studio
Requires: libvulkan.so.1()(64bit)
Requires: libEGL.so.1()(64bit)
Requires: libfontconfig.so.1()(64bit)
Recommends: xdg-desktop-portal

%description
Write and organize stories offline using local .lun projects, scenes,
index cards, an outline and snapshots. The interface is in Spanish.

%description -l es
Escribe y organiza historias sin conexión con proyectos locales .lun,
escenas, fichas, esquema e instantáneas.

%install
mkdir -p "%{buildroot}"
cp -a "%{_sourcedir}/usr" "%{buildroot}/"

%files
%{_bindir}/lunita-studio
%{_datadir}/applications/me.lunita.Studio.desktop
%{_datadir}/icons/hicolor/scalable/apps/me.lunita.Studio.svg
%{_datadir}/mime/packages/me.lunita.Studio.xml
%{_datadir}/doc/lunita-studio
%{_datadir}/thumbnailers/me.lunita.Studio.thumbnailer
