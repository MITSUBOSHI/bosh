FROM archlinux:base
RUN pacman -Syu --noconfirm --needed base-devel rustup python zsh direnv git \
    && useradd --create-home builder
WORKDIR /work
COPY --chown=builder:builder . .
RUN chown builder:builder /work
USER builder
RUN rustup toolchain install "$(python -c 'import tomllib; print(tomllib.load(open("rust-toolchain.toml", "rb"))["toolchain"]["channel"])')" --profile minimal \
    && python scripts/package.py arch --output /work/dist/arch \
    && cd /work/dist/arch \
    && makepkg --cleanbuild --noconfirm \
    && makepkg --printsrcinfo > .SRCINFO
USER root
RUN before=$(sha256sum /etc/shells) \
    && pacman -U --noconfirm /work/dist/arch/bosh-shell-*.pkg.tar.zst \
    && bosh --version \
    && test "$(bosh -c 'printf installed')" = installed \
    && bosh -c 'bosh-plugin load /usr/share/bosh-shell/examples/plugins/project.plugin.bosh; project_info' \
    && pacman -U --noconfirm /work/dist/arch/bosh-shell-*.pkg.tar.zst \
    && pacman -R --noconfirm bosh-shell \
    && test ! -e /usr/bin/bosh \
    && test ! -e /usr/bin/bosh-shell \
    && test "$(sha256sum /etc/shells)" = "$before" \
    && mkdir /out \
    && cp /work/dist/arch/*.pkg.tar.zst /work/dist/arch/PKGBUILD /work/dist/arch/.SRCINFO /work/dist/arch/bosh-*.tar.gz /out/
CMD ["/bin/bash"]
