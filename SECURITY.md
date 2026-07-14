# Seguridad y contenido excluido

Este repositorio es **público** (MIT). No debe contener secretos ni detalles
que faciliten atacar el despliegue productivo.

## No publicar nunca

- Archivos `.env`, `.env.*.local`, `*.pem`, `*.key`
- Client IDs / secrets de Google, Auth0, Cognito, AWS, Cloudflare
- IPs o hostnames privados de orquestador / EC2 / Lambda
- Tokens, cookies de sesión, dumps de DynamoDB o datos de estudiantes
- Scripts de deploy con cuentas personales embebidas

## Qué sí es OK

- Código del combinador WASM
- Documentación de algoritmo y diagramas conceptuales
- JSON de **ejemplo** (sintéticos)
- Logos de marca KursLogic

## Reportes

Si encuentras un secreto en un commit, avisa a los mantenedores de inmediato
para rotar credenciales. No abras un issue público pegando el secreto completo.
