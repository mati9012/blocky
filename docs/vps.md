# Blocky na VPS za nginx

## 1. Panel jako usługa

Zaloguj się jako zwykły użytkownik, nie root. Blocky sam poprosi o sudo, a usługa odmówi instalacji jako root, żeby panel, serwery Minecraft i pluginy nie działały z pełnymi uprawnieniami.

```bash
blocky service install --host 127.0.0.1 --port 8080 --behind-proxy
```

- `--host 127.0.0.1` sprawia, że panel jest dostępny tylko przez nginx, a nie bezpośrednio z internetu.
- `--behind-proxy` każe ufać nagłówkom `X-Forwarded-For`, `X-Forwarded-Proto` i `X-Forwarded-Host`, ale tylko od połączeń z tego samego komputera. Dzięki temu limit logowań liczy prawdziwe IP, a ciasteczko sesji dostaje flagę `Secure`.

## 2. nginx

Panel musi stać pod główną ścieżką domeny lub subdomeny, np. `panel.example.com`.

```nginx
server {
    listen 443 ssl;
    server_name panel.example.com;

    ssl_certificate     /etc/letsencrypt/live/panel.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/panel.example.com/privkey.pem;

    client_max_body_size 512m;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 1h;
        proxy_request_buffering off;
    }
}

server {
    listen 80;
    server_name panel.example.com;
    return 301 https://$host$request_uri;
}
```

- `client_max_body_size 512m` pozwala wgrywać pliki do limitu panelu (512 MB). Domyślny limit nginx to 1 MB.
- `Upgrade` i `Connection` są potrzebne do konsoli na żywo (WebSocket). Panel wysyła ping co 30 s, a strona sama łączy się ponownie po zerwaniu.
- Certyfikat najprościej dostać przez `certbot --nginx -d panel.example.com`.

## 3. Firewall

Otwórz tylko 80 i 443 dla nginx oraz porty serwerów Minecraft (domyślnie 25565). Portu 8080 nie otwieraj.

```bash
sudo ufw allow 80,443/tcp
sudo ufw allow 25565/tcp
```

## Bez nginx

Panel może sam serwować HTTPS: `blocky service install --cert fullchain.pem --key privkey.pem`. Bez HTTPS hasła idą przez sieć otwartym tekstem.

## Role

Operator może wgrywać pluginy i edytować pliki serwera, czyli praktycznie uruchamiać kod na maszynie. Dawaj tę rolę tylko zaufanym osobom.
