# Red y seguridad

> Usa estas herramientas solo en equipos y redes **tuyos** o con autorización.

## Ver tu red
```
ip a            # direcciones
ip r            # rutas
ss -tulpn       # puertos abiertos y quién los usa
lsof -i :80     # qué programa usa el puerto 80
```
Atajos: `myip`, `route`, `ports`.

## Diagnóstico
```
dig ejemplo.com           # DNS
mtr ejemplo.com           # ruta y pérdida de paquetes en tiempo real
curl -I https://ejemplo.com   # cabeceras de una web
openssl s_client -connect ejemplo.com:443 -servername ejemplo.com   # certificado
```

## Puertos y servicios
```
telnet host 25      # probar un puerto
nc -zv host 22      # ¿está abierto el puerto 22?
sudo nmap -sV host  # servicios y versiones (necesita sudo)
sudo tcpdump -i any -n port 53   # capturar tráfico
```
`nmap` y `tcpdump` piden `sudo`. Dentro de una **caja** no hay esos permisos: úsalos en el sistema.

## Túneles y copias
```
ssh -L 5432:localhost:5432 usuario@servidor   # túnel local
rsync -avz --progress origen/ destino/        # sincronizar archivos
```

## Más herramientas en una caja
`owee-dev init --with bash,redes` instala `tshark`, `ncat`, `socat`, `iperf3`, `ansible`, `lynis`, `shellcheck`… Mira [Cajas de desarrollo](04-cajas-de-desarrollo.md).

## Tu equipo
- **Cortafuegos** activo por defecto. **Secure Boot** y **cifrado de disco** (LUKS) disponibles en la instalación.
- Compartir una carpeta (SMB): Archivos → Propiedades → Compartir.
