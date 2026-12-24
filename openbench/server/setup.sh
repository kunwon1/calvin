#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Turns a new Ubuntu 24.04 server into Calvin's OpenBench server. Run as root,
# from the folder that holds this file:
#
#   bash setup.sh install NAME      everything but the certificate
#   bash setup.sh certificate NAME  the certificate, then the website opens
#
# NAME is the server's domain name. It is not written in this repository. The
# second step accepts the terms of Let's Encrypt, so David says yes to it
# first; NAME must point at the server by then. Both steps can be run again.
# Until the certificate is there, port 80 answers nothing but its check, so no
# password can travel unencrypted.

set -euo pipefail

OPENBENCH=32e899ddfba4e014ea36a13c1c8e2b1960308df2
FASTCHESS=87bf681f3d82aaf6bdd95eaccfa9e790d15a1424
HOME_FOLDER=/srv/openbench
CODE=$HOME_FOLDER/OpenBench
PYTHON=$HOME_FOLDER/venv/bin/python
SECRET=/etc/openbench/secret-key
BACKUPS=/srv/openbench-backups
HERE=$(cd "$(dirname "$0")" && pwd)

step=${1:-}
name=${2:-}
[[ $name =~ ^[a-z0-9-]+(\.[a-z0-9-]+)+$ ]] || { echo "give the server's domain name" >&2; exit 1; }
[ "$(id -u)" = 0 ] || { echo "run as root" >&2; exit 1; }

as_openbench() { runuser -u openbench -- "$@"; }

packages() {
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -q
    apt-get install -yq git python3-venv python3-dev build-essential pkg-config \
        default-libmysqlclient-dev mysql-server nginx certbot ufw unattended-upgrades
}

firewall() {
    ufw allow OpenSSH
    ufw allow 80/tcp
    ufw allow 443/tcp
    ufw --force enable
}

# The database takes no password: only the Linux user `openbench`, on this
# machine, may open it.
database() {
    systemctl enable --now mysql
    mysql <<'SQL'
CREATE DATABASE IF NOT EXISTS openbench CHARACTER SET utf8mb4;
CREATE USER IF NOT EXISTS 'openbench'@'localhost' IDENTIFIED WITH auth_socket;
GRANT ALL PRIVILEGES ON openbench.* TO 'openbench'@'localhost';
SQL
}

code() {
    id openbench >/dev/null 2>&1 ||
        useradd --system --create-home --home-dir "$HOME_FOLDER" --shell /usr/sbin/nologin openbench
    # nginx reads the networks and games that OpenBench stores.
    usermod -aG openbench www-data
    chmod 750 "$HOME_FOLDER"
    [ -d "$CODE/.git" ] || as_openbench git clone -q https://github.com/AndyGrant/OpenBench "$CODE"
    as_openbench git -C "$CODE" fetch -q origin
    as_openbench git -C "$CODE" checkout -qf "$OPENBENCH"
    [ -x "$PYTHON" ] || as_openbench python3 -m venv "$HOME_FOLDER/venv"
    as_openbench "$PYTHON" -m pip install -q --no-cache-dir -r "$CODE/requirements.txt" mysqlclient gunicorn
}

settings() {
    install -d -m 750 -g openbench /etc/openbench
    [ -s "$SECRET" ] || (umask 027; python3 -c 'import secrets; print(secrets.token_urlsafe(64))' >"$SECRET")
    chown root:openbench "$SECRET"
    chmod 640 "$SECRET"
    cat >"$CODE/OpenSite/calvin.py" <<PY
SECRET_KEY = open('$SECRET').read().strip()
DEBUG = False
ALLOWED_HOSTS = ['$name']
CSRF_TRUSTED_ORIGINS = ['https://$name']
SECURE_PROXY_SSL_HEADER = ('HTTP_X_FORWARDED_PROTO', 'https')
SESSION_COOKIE_SECURE = True
CSRF_COOKIE_SECURE = True
STATIC_ROOT = '$HOME_FOLDER/static'
DATABASES = {
    'default': {
        'ENGINE': 'django.db.backends.mysql',
        'NAME': 'openbench',
        'USER': 'openbench',
        'OPTIONS': {'unix_socket': '/var/run/mysqld/mysqld.sock'},
    }
}
PY
    # The checkout above put the file back as OpenBench has it.
    printf '\nfrom OpenSite.calvin import *\n' >>"$CODE/OpenSite/settings.py"
    python3 - "$CODE/Config/config.json" "$OPENBENCH" "$FASTCHESS" <<'PY'
import json, sys
path, openbench, fastchess = sys.argv[1:]
with open(path) as file:
    config = json.load(file)
changes = {
    'client_repo_ref': openbench,
    'fastchess_repo_ref': fastchess,
    'require_login_to_view': True,
    'require_manual_registration': True,
    'use_x_accel_redirect': True,
}
missing = set(changes) - set(config)
if missing:
    sys.exit(f'OpenBench has no such settings any more: {missing}')
config.update(changes)
with open(path, 'w') as file:
    json.dump(config, file, indent=4)
PY
    chown openbench:openbench "$CODE/OpenSite/calvin.py"
    install -d -o openbench -g openbench -m 750 "$CODE/Media" "$HOME_FOLDER/static"
}

manage() { (cd "$CODE" && as_openbench "$PYTHON" manage.py "$@"); }

contents() {
    manage migrate --no-input
    manage collectstatic --no-input
    # A folder `openbench` can read, whoever's home this one is in.
    local readable
    readable=$(mktemp -d)
    cp "$HERE/calvin.json" "$HERE/8moves_v3.pgn.json" "$readable"
    chown -R openbench: "$readable"
    manage import_books "$readable/8moves_v3.pgn.json"
    manage shell -c "
import json
from OpenBench.models import EngineConfig
from OpenBench.presets import verify_engine_presets
wanted = json.load(open('$readable/calvin.json'))
wrong = verify_engine_presets(wanted['presets'])
assert wrong is None, wrong
EngineConfig.objects.update_or_create(name='Calvin', defaults=wanted)
print('Calvin is set up')
"
    rm -r "$readable"
}

service() {
    cat >/etc/systemd/system/openbench.service <<UNIT
[Unit]
Description=OpenBench
After=network.target mysql.service
Requires=mysql.service

[Service]
User=openbench
Group=openbench
UMask=0027
WorkingDirectory=$CODE
ExecStart=$HOME_FOLDER/venv/bin/gunicorn OpenSite.wsgi:application --bind 127.0.0.1:8000 --workers 3 --timeout 120
# OpenBench finishes writing its game archives when asked to stop.
KillMode=mixed
TimeoutStopSec=90
Restart=on-failure
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=full

[Install]
WantedBy=multi-user.target
UNIT
    # The dump holds password hashes, so only root reads it.
    cat >/usr/local/sbin/openbench-backup <<BACKUP
#!/usr/bin/env bash
set -euo pipefail
umask 077
mkdir -p $BACKUPS
file=$BACKUPS/openbench-\$(date -u +%Y%m%dT%H%M%SZ).sql.gz
mysqldump --single-transaction openbench | gzip >"\$file.part"
mv "\$file.part" "\$file"
find $BACKUPS -name 'openbench-*.sql.gz' -mtime +14 -delete
BACKUP
    chmod 755 /usr/local/sbin/openbench-backup
    cat >/etc/systemd/system/openbench-backup.service <<'UNIT'
[Unit]
Description=Copy of OpenBench's database

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/openbench-backup
UNIT
    cat >/etc/systemd/system/openbench-backup.timer <<'UNIT'
[Unit]
Description=Daily copy of OpenBench's database

[Timer]
OnCalendar=*-*-* 09:00:00 UTC
Persistent=true

[Install]
WantedBy=timers.target
UNIT
    systemctl daemon-reload
    systemctl enable openbench
    systemctl restart openbench
    systemctl enable --now openbench-backup.timer
}

website() {
    install -d /var/www/certificate
    local certificate=/etc/letsencrypt/live/$name
    {
        cat <<NGINX
server {
    listen 80;
    listen [::]:80;
    server_name $name;
    location /.well-known/acme-challenge/ { root /var/www/certificate; }
    location / { return $([ -e "$certificate/fullchain.pem" ] && echo "301 https://$name\$request_uri" || echo 503); }
}
NGINX
        [ ! -e "$certificate/fullchain.pem" ] || cat <<NGINX
server {
    listen 443 ssl;
    listen [::]:443 ssl;
    server_name $name;
    ssl_certificate $certificate/fullchain.pem;
    ssl_certificate_key $certificate/privkey.pem;
    ssl_protocols TLSv1.2 TLSv1.3;
    add_header Strict-Transport-Security "max-age=31536000" always;
    client_max_body_size 250M;

    location /static/ { alias $HOME_FOLDER/static/; }
    location /x-accel-media/ {
        internal;
        alias $CODE/Media/;
    }
    location / {
        proxy_pass http://127.0.0.1:8000;
        proxy_read_timeout 120s;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$remote_addr;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }
}
NGINX
    } >/etc/nginx/sites-available/openbench
    ln -sf /etc/nginx/sites-available/openbench /etc/nginx/sites-enabled/openbench
    rm -f /etc/nginx/sites-enabled/default
    nginx -t
    # A restart, so that nginx also picks up its new group.
    systemctl restart nginx
}

certificate() {
    certbot certonly --webroot -w /var/www/certificate -d "$name" --non-interactive \
        --agree-tos --register-unsafely-without-email --keep-until-expiring \
        --deploy-hook 'systemctl reload nginx'
}

case $step in
install)
    packages
    firewall
    database
    code
    settings
    contents
    service
    website
    openbench-backup
    echo "installed; next: point the name at this server, then the certificate"
    ;;
certificate)
    certificate
    website
    echo "open: https://$name"
    ;;
*)
    echo "usage: setup.sh install|certificate NAME" >&2
    exit 1
    ;;
esac
