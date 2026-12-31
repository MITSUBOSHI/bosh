#!/bin/sh
set -eu
package=$1
before=$(sha256sum /etc/shells)
apt-get install -y --no-install-recommends "$package"
bosh --version
[ "$(bosh -c 'x=installed; printf "%s" "$x"')" = installed ]
bosh -c 'bosh-plugin load /usr/share/bosh-shell/examples/plugins/project.plugin.bosh; project_info'
[ "$(dpkg-query -W -f='${Package}' bosh-shell)" = bosh-shell ]
dpkg-query -L bosh-shell | grep -qx /usr/bin/bosh
[ /usr/bin/bosh -ef /usr/bin/bosh-shell ]
dpkg -i "$package"
apt-get remove -y bosh-shell
[ ! -e /usr/bin/bosh-shell ]
[ ! -e /usr/bin/bosh ]
[ "$(sha256sum /etc/shells)" = "$before" ]
