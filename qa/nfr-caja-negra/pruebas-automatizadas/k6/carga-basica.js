// Checklist 15 — carga y concurrencia básica con k6. Solo contra entorno de PRUEBAS.
// Uso: k6 run -e QA_BASE_URL=http://localhost:8000 -e QA_TOKEN=xxx -e QA_RUTA=/api/recursos carga-basica.js
import http from 'k6/http';
import { check, sleep } from 'k6';

export const options = {
  vus: 20,
  duration: '30s',
  thresholds: {
    http_req_failed: ['rate<0.01'],     // < 1% de errores
    http_req_duration: ['p(95)<800'],   // p95 < 800 ms (ajustar al SLA acordado)
  },
};

export default function () {
  const base = __ENV.QA_BASE_URL;
  const ruta = __ENV.QA_RUTA || '/';
  const res = http.get(`${base}${ruta}`, { headers: { Authorization: `Bearer ${__ENV.QA_TOKEN || ''}` } });
  check(res, { 'status < 500': (r) => r.status < 500 });
  sleep(1);
}
