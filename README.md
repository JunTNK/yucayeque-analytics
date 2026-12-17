# Yucayeque Analytics

Analítica web respetuosa con la privacidad. El MVP registra vistas de página sin cookies, almacenamiento local ni identificadores persistentes.

## Estado

Prototipo local: API en Rust (Axum) y panel en TypeScript (Vite). Los eventos se guardan en memoria y se pierden al reiniciar el servidor. No está listo para producción ni para exponerse a Internet.

## Requisitos

- Rust estable
- Node.js y npm

## Desarrollo local

1. Inicia la API:

   ```sh
   cargo run
   ```

   Por defecto escucha en `127.0.0.1:8080`. `ALLOWED_ORIGINS` permite configurar los orígenes autorizados, separados por comas. El valor predeterminado es `http://localhost:5173`.

2. En otra terminal, inicia el panel:

   ```sh
   cd frontend
   npm install
   npm run dev
   ```

   Abre la URL que muestra Vite. El panel solicita las métricas del sitio de demostración `demo`.

## Instrumentar un sitio

Después de desplegar la API bajo HTTPS y configurar `ALLOWED_ORIGINS`, añade este fragmento antes de cerrar `</head>`:

```html
<script
  defer
  src="https://analytics.example.com/tracker.js"
  data-site-id="mi-sitio"
></script>
```

El tracker envía únicamente la ruta sin query string ni fragmento, y el origen del referrer. No lee ni escribe cookies, `localStorage` o `sessionStorage`, y no conserva IP, user-agent ni identificadores de visitante.

## API

- `GET /health`: comprobación básica.
- `POST /api/events`: recibe una vista de página. Requiere un `Origin` incluido en `ALLOWED_ORIGINS`.
- `GET /api/stats?site_id=mi-sitio`: vistas de las últimas 24 horas, páginas y referrers principales. También requiere un origen permitido.

Los eventos se limitan a 8 KiB por petición, se mantienen en memoria por un máximo de siete días y el buffer está acotado. Este prototipo no incluye persistencia, autenticación del panel, gestión de sitios ni protección contra falsificación de eventos; no lo expongas públicamente como servicio de producción.

## Privacidad

La ausencia de cookies no garantiza por sí sola el cumplimiento legal. Antes de usarlo con tráfico real, revisa las normas aplicables, configura TLS y controles de acceso, añade almacenamiento duradero con retención configurable y documenta el tratamiento de datos.

## Licencia

Apache-2.0. Consulta [`LICENSE`](LICENSE).
