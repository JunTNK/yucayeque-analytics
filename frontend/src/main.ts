import "./style.css";

interface CountedValue {
  value: string;
  count: number;
}

interface HourlyCount {
  hour: number;
  views: number;
}

interface DashboardStats {
  site_id: string;
  pageviews: number;
  pages_count: number;
  referrers_count: number;
  top_pages: CountedValue[];
  top_referrers: CountedValue[];
  hourly: HourlyCount[];
}

const siteId = new URLSearchParams(window.location.search).get("site") ?? "demo";
const notice = document.querySelector<HTMLElement>("#status-notice");

function setText(selector: string, value: string): void {
  const element = document.querySelector<HTMLElement>(selector);
  if (!element) throw new Error(`Missing dashboard element: ${selector}`);
  element.textContent = value;
}

function showNotice(message: string): void {
  if (!notice) throw new Error("Missing dashboard status element");
  notice.hidden = false;
  notice.textContent = message;
}

function renderRows(
  selector: string,
  rows: CountedValue[],
  emptyLabel: string,
): void {
  const container = document.querySelector<HTMLElement>(selector);
  if (!container) throw new Error(`Missing dashboard element: ${selector}`);
  container.replaceChildren();

  if (rows.length === 0) {
    const empty = document.createElement("div");
    empty.className = "empty-row";
    empty.textContent = emptyLabel;
    container.append(empty);
    return;
  }

  const maximum = Math.max(...rows.map((row) => row.count));
  for (const [index, row] of rows.entries()) {
    const item = document.createElement("div");
    item.className = "data-row";

    const label = document.createElement("span");
    label.className = "row-label";
    label.title = row.value;

    if (selector === "#top-referrers") {
      const favicon = document.createElement("span");
      favicon.className = "source-icon";
      favicon.textContent = row.value.replace(/^https?:\/\//, "").slice(0, 1).toUpperCase();
      label.append(favicon);
    } else {
      const number = document.createElement("span");
      number.className = "row-number";
      number.textContent = String(index + 1).padStart(2, "0");
      label.append(number);
    }

    const name = document.createElement("span");
    name.className = "row-name";
    name.textContent = row.value;
    label.append(name);

    const count = document.createElement("strong");
    count.className = "row-count";
    count.textContent = row.count.toLocaleString("es");

    const track = document.createElement("span");
    track.className = "row-track";
    const fill = document.createElement("i");
    fill.style.width = `${Math.max(8, (row.count / maximum) * 100)}%`;
    track.append(fill);

    item.append(label, count, track);
    container.append(item);
  }
}

function renderChart(points: HourlyCount[]): void {
  const chart = document.querySelector<HTMLElement>("#hourly-chart");
  if (!chart) throw new Error("Missing hourly chart");
  chart.replaceChildren();
  const maximum = Math.max(1, ...points.map((point) => point.views));

  for (const point of points) {
    const column = document.createElement("div");
    column.className = "chart-column";
    column.title = `${new Date(point.hour * 1000).toLocaleTimeString("es", {
      hour: "2-digit",
      minute: "2-digit",
    })} · ${point.views} vistas`;

    const bar = document.createElement("span");
    bar.style.height = `${Math.max(3, (point.views / maximum) * 100)}%`;
    if (point.views === maximum && point.views > 0) bar.classList.add("peak");

    const label = document.createElement("small");
    const date = new Date(point.hour * 1000);
    label.textContent = date.getHours() % 6 === 0
      ? date.toLocaleTimeString("es", { hour: "2-digit" })
      : "";

    column.append(bar, label);
    chart.append(column);
  }
}

function render(stats: DashboardStats): void {
  setText("#pageviews", stats.pageviews.toLocaleString("es"));
  setText("#pages-count", String(stats.pages_count));
  setText("#referrers-count", String(stats.referrers_count));
  renderChart(stats.hourly);
  renderRows("#top-pages", stats.top_pages, "Todavía no hay páginas registradas.");
  renderRows("#top-referrers", stats.top_referrers, "Todavía no hay fuentes registradas.");

  if (stats.pageviews === 0) {
    showNotice("Aún no hay vistas para este sitio. Instala el tracker y actualiza el panel.");
  }
}

async function loadDashboard(): Promise<void> {
  try {
    const response = await fetch(`/api/stats?site_id=${encodeURIComponent(siteId)}`);
    if (!response.ok) {
      throw new Error(`La API respondió ${response.status}`);
    }
    render((await response.json()) as DashboardStats);
  } catch (error) {
    const message = error instanceof Error ? error.message : "Error desconocido";
    showNotice(`No se pudieron cargar las métricas: ${message}. Comprueba que la API esté activa.`);
  }
}

void loadDashboard();
window.setInterval(() => void loadDashboard(), 30_000);
