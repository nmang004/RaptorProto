"""Generate self-contained HTML report for SERP timeline visualization."""

from __future__ import annotations

import json
import math
from collections import Counter, defaultdict
from html import escape as _esc
from typing import Any


def generate_html_report(
    keyword: str,
    rankings: list[dict[str, Any]],
    snapshots: list[dict[str, Any]],
) -> str:
    """Generate a self-contained dark-themed HTML report with D3.js timeline.

    Args:
        keyword: The search keyword being tracked.
        rankings: Timeline entries from parse_serp_snapshots().
        snapshots: Raw snapshot metadata (with timestamp, date).

    Returns:
        Complete HTML string.
    """
    if not rankings or not snapshots:
        return _empty_report(keyword)

    date_range = _date_range(rankings)
    snapshot_count = len(snapshots)

    # Build domain statistics
    domain_stats = _compute_domain_stats(rankings)
    top_domains = sorted(
        domain_stats.values(),
        key=lambda d: (-d["appearances"], d["avg_position"]),
    )

    # Build timeline data for D3 chart (top 10 most frequent domains)
    top_10_domains = [d["domain"] for d in top_domains[:10]]
    chart_data = _build_chart_data(rankings, top_10_domains)

    # Build sections
    header_html = _header_section(keyword, date_range, snapshot_count)
    density_html = _density_section(rankings, date_range)
    chart_html = _chart_section(chart_data, top_10_domains)
    leaderboard_html = _leaderboard_section(top_domains)
    volatility_html = _volatility_section(domain_stats)
    caveats_html = _caveats_section(snapshot_count, date_range)

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<meta name="generator" content="Raptor Fossil v0.1.0">
<title>Raptor Fossil &mdash; {_esc(keyword)}</title>
<style>
{_css()}
</style>
</head>
<body>
<div class="container">
    {header_html}
    {density_html}
    {chart_html}
    {leaderboard_html}
    {volatility_html}
    {caveats_html}
</div>
<script src="https://d3js.org/d3.v7.min.js"></script>
<script>
{_chart_js(chart_data, top_10_domains)}
</script>
<script>
{_table_js()}
</script>
</body>
</html>"""


def _empty_report(keyword: str) -> str:
    """Report for when no data is available."""
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="generator" content="Raptor Fossil v0.1.0">
<title>Raptor Fossil &mdash; {_esc(keyword)}</title>
<style>
body {{
    background: #0f1117;
    color: #e2e8f0;
    font-family: 'SF Mono', 'Cascadia Code', 'Fira Code', monospace;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    margin: 0;
}}
.empty {{ text-align: center; }}
.empty h2 {{ color: #22c55e; font-size: 1.5rem; }}
.empty p {{ color: #94a3b8; }}
</style>
</head>
<body>
<div class="empty">
    <h2>Raptor Fossil</h2>
    <p>{_esc(keyword)}</p>
    <p>No snapshot data available. No data to display.</p>
</div>
</body>
</html>"""


# ---------------------------------------------------------------------------
# Data computation
# ---------------------------------------------------------------------------

def _date_range(rankings: list[dict[str, Any]]) -> dict[str, str]:
    """Extract earliest and latest dates from rankings."""
    dates = [r["date"] for r in rankings if r.get("date")]
    if not dates:
        return {"start": "unknown", "end": "unknown"}
    return {"start": min(dates), "end": max(dates)}


def _compute_domain_stats(
    rankings: list[dict[str, Any]],
) -> dict[str, dict[str, Any]]:
    """Compute per-domain statistics across all snapshots."""
    stats: dict[str, dict[str, Any]] = {}

    for entry in rankings:
        for result in entry.get("results", []):
            domain = result["domain"]
            position = result["position"]

            if domain not in stats:
                stats[domain] = {
                    "domain": domain,
                    "appearances": 0,
                    "positions": [],
                    "best_position": position,
                    "worst_position": position,
                }

            s = stats[domain]
            s["appearances"] += 1
            s["positions"].append(position)
            if position < s["best_position"]:
                s["best_position"] = position
            if position > s["worst_position"]:
                s["worst_position"] = position

    # Compute averages and volatility (stddev)
    for s in stats.values():
        positions = s["positions"]
        n = len(positions)
        avg = sum(positions) / n
        s["avg_position"] = round(avg, 1)

        if n > 1:
            variance = sum((p - avg) ** 2 for p in positions) / (n - 1)
            s["stddev"] = round(math.sqrt(variance), 2)
        else:
            s["stddev"] = 0.0

        # Volatility rating
        if s["stddev"] < 2:
            s["volatility"] = "calm"
        elif s["stddev"] <= 5:
            s["volatility"] = "moderate"
        else:
            s["volatility"] = "volatile"

    return stats


def _build_chart_data(
    rankings: list[dict[str, Any]],
    top_domains: list[str],
) -> list[dict[str, Any]]:
    """Build data points for the D3 timeline chart."""
    data_points = []
    for entry in rankings:
        date = entry["date"]
        domain_positions: dict[str, int] = {}
        for result in entry.get("results", []):
            domain = result["domain"]
            if domain in top_domains and domain not in domain_positions:
                domain_positions[domain] = result["position"]

        for domain, position in domain_positions.items():
            data_points.append({
                "date": date,
                "domain": domain,
                "position": position,
            })

    return data_points


# ---------------------------------------------------------------------------
# HTML sections
# ---------------------------------------------------------------------------

def _header_section(
    keyword: str,
    date_range: dict[str, str],
    snapshot_count: int,
) -> str:
    """Report header with branding and metadata."""
    return f"""
    <div class="header">
        <h1>Raptor Fossil</h1>
        <div class="subtitle">Historical SERP Timeline</div>
        <div class="meta">
            <span class="keyword">{_esc(keyword)}</span>
            <span class="sep">&middot;</span>
            <span>{date_range["start"]} to {date_range["end"]}</span>
            <span class="sep">&middot;</span>
            <span>{snapshot_count} snapshots</span>
        </div>
    </div>"""


def _density_section(
    rankings: list[dict[str, Any]],
    date_range: dict[str, str],
) -> str:
    """Data density indicator showing which months have data."""
    if not rankings:
        return ""

    # Collect months with data
    months_with_data: set[str] = set()
    for entry in rankings:
        date = entry.get("date", "")
        if len(date) >= 7:
            months_with_data.add(date[:7])  # YYYY-MM

    # Generate month range
    start = date_range["start"][:7]
    end = date_range["end"][:7]
    all_months = _month_range(start, end)

    if not all_months:
        return ""

    cells = ""
    for month in all_months:
        has_data = month in months_with_data
        css_class = "density-cell active" if has_data else "density-cell"
        label = month[5:7]  # just the month number
        cells += f'<div class="{css_class}" title="{month}">{label}</div>\n'

    coverage = len(months_with_data)
    total = len(all_months)
    pct = round(coverage / total * 100) if total > 0 else 0

    return f"""
    <div class="section">
        <div class="section-title">Data Coverage</div>
        <p class="section-desc">
            {coverage} of {total} months have snapshot data ({pct}% coverage).
            Green cells indicate months with at least one archived SERP.
        </p>
        <div class="density-bar">
            {cells}
        </div>
    </div>"""


def _month_range(start: str, end: str) -> list[str]:
    """Generate list of YYYY-MM strings from start to end inclusive."""
    months = []
    if not start or not end:
        return months

    try:
        sy, sm = int(start[:4]), int(start[5:7])
        ey, em = int(end[:4]), int(end[5:7])
    except (ValueError, IndexError):
        return months

    y, m = sy, sm
    while (y, m) <= (ey, em):
        months.append(f"{y:04d}-{m:02d}")
        m += 1
        if m > 12:
            m = 1
            y += 1
    return months


def _chart_section(
    chart_data: list[dict[str, Any]],
    top_domains: list[str],
) -> str:
    """D3.js timeline chart placeholder with legend."""
    if not chart_data:
        return ""

    # Build legend items
    colors = [
        "#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd",
        "#8c564b", "#e377c2", "#7f7f7f", "#bcbd22", "#17becf",
    ]
    legend_items = ""
    for i, domain in enumerate(top_domains):
        color = colors[i % len(colors)]
        legend_items += (
            f'<div class="legend-item">'
            f'<span class="legend-swatch" style="background:{color}"></span>'
            f'<span class="legend-label">{_esc(domain)}</span>'
            f'</div>\n'
        )

    return f"""
    <div class="section">
        <div class="section-title">Ranking Timeline</div>
        <p class="section-desc">
            Position over time for top domains. Lower position numbers (top of chart) = higher ranking.
            Y-axis is inverted: #1 is at the top.
        </p>
        <div class="chart-container">
            <div id="timeline-chart"></div>
            <div class="chart-legend">
                {legend_items}
            </div>
        </div>
        <div id="chart-tooltip" class="chart-tooltip"></div>
    </div>"""


def _leaderboard_section(top_domains: list[dict[str, Any]]) -> str:
    """Domain leaderboard table."""
    rows = ""
    for i, d in enumerate(top_domains, 1):
        rows += (
            f'<tr>'
            f'<td class="num">{i}</td>'
            f'<td>{_esc(d["domain"])}</td>'
            f'<td class="num">{d["appearances"]}</td>'
            f'<td class="num">{d["avg_position"]}</td>'
            f'<td class="num">{d["best_position"]}</td>'
            f'<td class="num">{d["worst_position"]}</td>'
            f'</tr>'
        )

    return f"""
    <div class="section">
        <div class="section-title">Domain Leaderboard</div>
        <p class="section-desc">
            Domains ranked by frequency of appearance in organic results.
        </p>
        <table class="data-table sortable" id="leaderboard-table">
            <thead>
                <tr>
                    <th data-sort="number">#</th>
                    <th data-sort="string">Domain</th>
                    <th data-sort="number">Appearances</th>
                    <th data-sort="number">Avg Position</th>
                    <th data-sort="number">Best</th>
                    <th data-sort="number">Worst</th>
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
    </div>"""


def _volatility_section(domain_stats: dict[str, dict[str, Any]]) -> str:
    """Per-domain volatility scoring with visual indicators."""
    sorted_domains = sorted(
        domain_stats.values(),
        key=lambda d: (-d["stddev"], d["domain"]),
    )

    rows = ""
    for d in sorted_domains:
        vol = d["volatility"]
        color_map = {"calm": "green", "moderate": "yellow", "volatile": "red"}
        badge_class = color_map.get(vol, "")

        rows += (
            f'<tr>'
            f'<td>{_esc(d["domain"])}</td>'
            f'<td class="num">{d["stddev"]}</td>'
            f'<td><span class="badge badge-{badge_class}">{vol}</span></td>'
            f'<td class="num">{d["appearances"]}</td>'
            f'<td class="num">{d["avg_position"]}</td>'
            f'</tr>'
        )

    return f"""
    <div class="section">
        <div class="section-title">Volatility Score</div>
        <p class="section-desc">
            Standard deviation of ranking positions per domain.
            Calm (stddev &lt;2) = stable ranking.
            Moderate (2-5) = some movement.
            Volatile (&gt;5) = significant ranking fluctuation.
        </p>
        <table class="data-table sortable" id="volatility-table">
            <thead>
                <tr>
                    <th data-sort="string">Domain</th>
                    <th data-sort="number">Std Dev</th>
                    <th data-sort="string">Rating</th>
                    <th data-sort="number">Appearances</th>
                    <th data-sort="number">Avg Position</th>
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
    </div>"""


def _caveats_section(snapshot_count: int, date_range: dict[str, str]) -> str:
    """Transparency section about data limitations."""
    return f"""
    <div class="section caveats-section">
        <div class="section-title">Data Coverage and Limitations</div>
        <div class="caveats-list">
            <div class="caveat-item">
                <div class="caveat-label">Snapshot Coverage</div>
                <div class="caveat-text">
                    This report is based on {snapshot_count} archived snapshots
                    from the Wayback Machine, spanning {_esc(date_range["start"])}
                    to {_esc(date_range["end"])}. Coverage may be sparse -- the
                    Wayback Machine does not capture every search result page,
                    and frequency varies by period.
                </div>
            </div>
            <div class="caveat-item">
                <div class="caveat-label">Point-in-Time Data</div>
                <div class="caveat-text">
                    Each snapshot represents a single point-in-time capture.
                    Google search results change continuously, so positions
                    between snapshots are unknown. Trends shown are
                    interpolated between available data points.
                </div>
            </div>
            <div class="caveat-item">
                <div class="caveat-label">Personalization</div>
                <div class="caveat-text">
                    Google personalizes results based on location, search
                    history, device, and other factors. Archived results
                    may not match what any specific user would have seen.
                    Treat this data as directional, not absolute.
                </div>
            </div>
            <div class="caveat-item">
                <div class="caveat-label">Parsing Limitations</div>
                <div class="caveat-text">
                    Google frequently changes its SERP HTML structure.
                    Older snapshots may use layouts that the parser cannot
                    fully interpret, potentially resulting in missing results
                    for some time periods.
                </div>
            </div>
        </div>
    </div>"""


# ---------------------------------------------------------------------------
# CSS
# ---------------------------------------------------------------------------

def _css() -> str:
    return """
:root {
    --bg: #0f1117;
    --surface: #1a1d27;
    --surface2: #232535;
    --border: #2d3045;
    --text: #e2e8f0;
    --text-dim: #8b8fa3;
    --accent: #22c55e;
    --cyan: #06b6d4;
    --yellow: #f59e0b;
    --red: #ef4444;
    --green: #22c55e;
}

* { margin: 0; padding: 0; box-sizing: border-box; }

body {
    background: var(--bg);
    color: var(--text);
    font-family: 'SF Mono', 'Cascadia Code', 'Fira Code', monospace;
    font-size: 14px;
    line-height: 1.6;
}

.container { max-width: 1200px; margin: 0 auto; padding: 2rem; }

/* Header */
.header {
    margin-bottom: 2rem;
    border-bottom: 1px solid var(--border);
    padding-bottom: 1.5rem;
}
.header h1 {
    color: var(--accent);
    font-size: 1.5rem;
    letter-spacing: 0.05em;
}
.header .subtitle {
    color: var(--text-dim);
    font-size: 0.85rem;
    margin-top: 0.25rem;
}
.header .meta {
    margin-top: 0.75rem;
    font-size: 0.85rem;
    color: var(--text-dim);
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
}
.header .keyword {
    color: var(--cyan);
    font-weight: 700;
}
.header .sep {
    color: var(--border);
}

/* Sections */
.section {
    margin-bottom: 2.5rem;
}
.section-title {
    font-size: 1.1rem;
    font-weight: 700;
    color: var(--accent);
    margin-bottom: 0.5rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
}
.section-desc {
    color: var(--text-dim);
    font-size: 0.85rem;
    margin-bottom: 1rem;
}

/* Data density bar */
.density-bar {
    display: flex;
    gap: 2px;
    flex-wrap: wrap;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem;
}
.density-cell {
    width: 32px;
    height: 28px;
    background: var(--surface2);
    border-radius: 3px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 0.65rem;
    color: var(--text-dim);
    cursor: default;
}
.density-cell.active {
    background: rgba(34, 197, 94, 0.3);
    color: var(--accent);
    font-weight: 600;
}

/* Chart */
.chart-container {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 1.5rem;
}
#timeline-chart {
    width: 100%;
    min-height: 400px;
}
#timeline-chart svg {
    width: 100%;
    height: 100%;
}
.chart-legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-top: 1rem;
    padding-top: 1rem;
    border-top: 1px solid var(--border);
}
.legend-item {
    display: flex;
    align-items: center;
    gap: 0.4rem;
}
.legend-swatch {
    width: 12px;
    height: 12px;
    border-radius: 2px;
    flex-shrink: 0;
}
.legend-label {
    font-size: 0.75rem;
    color: var(--text-dim);
}
.chart-tooltip {
    position: fixed;
    background: var(--surface2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.5rem 0.75rem;
    font-size: 0.8rem;
    color: var(--text);
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.15s;
    z-index: 1000;
    white-space: nowrap;
}

/* Tables */
.data-table {
    width: 100%;
    border-collapse: collapse;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
}
.data-table th {
    background: var(--surface2);
    color: var(--text-dim);
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 0.75rem 1rem;
    text-align: left;
    cursor: pointer;
    user-select: none;
    white-space: nowrap;
}
.data-table th:hover { color: var(--text); }
.data-table th.sort-asc::after { content: " ^"; }
.data-table th.sort-desc::after { content: " v"; }
.data-table td {
    padding: 0.6rem 1rem;
    border-top: 1px solid var(--border);
    font-size: 0.85rem;
}
.data-table .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
}

/* Badges */
.badge {
    display: inline-block;
    padding: 0.15rem 0.5rem;
    border-radius: 4px;
    font-size: 0.75rem;
    font-weight: 600;
}
.badge-green { background: rgba(34, 197, 94, 0.2); color: var(--green); }
.badge-yellow { background: rgba(245, 158, 11, 0.2); color: var(--yellow); }
.badge-red { background: rgba(239, 68, 68, 0.2); color: var(--red); }

/* Caveats */
.caveats-section {
    border-top: 1px solid var(--border);
    padding-top: 2rem;
}
.caveats-list {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 1rem;
}
.caveat-item {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 1rem;
}
.caveat-label {
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--yellow);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-bottom: 0.5rem;
}
.caveat-text {
    font-size: 0.8rem;
    color: var(--text-dim);
    line-height: 1.5;
}

/* D3 chart styles */
.axis text {
    fill: var(--text-dim);
    font-family: 'SF Mono', 'Cascadia Code', 'Fira Code', monospace;
    font-size: 11px;
}
.axis line, .axis path {
    stroke: var(--border);
}
.grid line {
    stroke: var(--border);
    stroke-opacity: 0.3;
}
.grid path {
    stroke-width: 0;
}

/* Responsive */
@media (max-width: 768px) {
    .caveats-list { grid-template-columns: 1fr; }
    .density-cell { width: 24px; height: 22px; font-size: 0.55rem; }
}

@media print {
    body { background: #fff; color: #333; }
    .data-table th { background: #eee; color: #333; }
    .chart-container { border-color: #ccc; }
}
"""


# ---------------------------------------------------------------------------
# JavaScript: D3 chart
# ---------------------------------------------------------------------------

def _chart_js(
    chart_data: list[dict[str, Any]],
    top_domains: list[str],
) -> str:
    """Generate D3.js code for the timeline chart."""
    data_json = json.dumps(chart_data)
    domains_json = json.dumps(top_domains)

    return f"""
(function() {{
    var rawData = {data_json};
    var domains = {domains_json};

    if (!rawData.length || typeof d3 === 'undefined') return;

    var container = document.getElementById('timeline-chart');
    if (!container) return;

    var margin = {{top: 20, right: 30, bottom: 50, left: 50}};
    var containerWidth = container.clientWidth || 800;
    var width = containerWidth - margin.left - margin.right;
    var height = 380 - margin.top - margin.bottom;

    var svg = d3.select('#timeline-chart')
        .append('svg')
        .attr('width', width + margin.left + margin.right)
        .attr('height', height + margin.top + margin.bottom)
        .append('g')
        .attr('transform', 'translate(' + margin.left + ',' + margin.top + ')');

    // Parse dates
    var parseDate = d3.timeParse('%Y-%m-%d');
    rawData.forEach(function(d) {{
        d.dateObj = parseDate(d.date);
    }});

    // Find max position for Y domain
    var maxPos = d3.max(rawData, function(d) {{ return d.position; }}) || 10;
    maxPos = Math.max(maxPos, 10);

    // Scales
    var x = d3.scaleTime()
        .domain(d3.extent(rawData, function(d) {{ return d.dateObj; }}))
        .range([0, width]);

    var y = d3.scaleLinear()
        .domain([1, maxPos + 1])
        .range([0, height]);

    var color = d3.scaleOrdinal(d3.schemeCategory10)
        .domain(domains);

    // Grid lines
    svg.append('g')
        .attr('class', 'grid')
        .attr('transform', 'translate(0,' + height + ')')
        .call(d3.axisBottom(x).tickSize(-height).tickFormat(''));

    svg.append('g')
        .attr('class', 'grid')
        .call(d3.axisLeft(y).tickSize(-width).tickFormat(''));

    // X axis
    svg.append('g')
        .attr('class', 'axis')
        .attr('transform', 'translate(0,' + height + ')')
        .call(d3.axisBottom(x).ticks(d3.timeMonth.every(1)).tickFormat(d3.timeFormat('%b %Y')))
        .selectAll('text')
        .attr('transform', 'rotate(-45)')
        .style('text-anchor', 'end');

    // Y axis (inverted: 1 at top)
    svg.append('g')
        .attr('class', 'axis')
        .call(d3.axisLeft(y).ticks(maxPos).tickFormat(function(d) {{ return '#' + d; }}));

    // Y axis label
    svg.append('text')
        .attr('transform', 'rotate(-90)')
        .attr('y', -margin.left + 12)
        .attr('x', -height / 2)
        .attr('text-anchor', 'middle')
        .style('fill', '#8b8fa3')
        .style('font-size', '11px')
        .text('Ranking Position');

    // Line generator
    var line = d3.line()
        .x(function(d) {{ return x(d.dateObj); }})
        .y(function(d) {{ return y(d.position); }})
        .curve(d3.curveMonotoneX);

    // Group data by domain
    var grouped = d3.group(rawData, function(d) {{ return d.domain; }});

    // Draw lines
    var tooltip = document.getElementById('chart-tooltip');

    grouped.forEach(function(points, domain) {{
        var sorted = points.sort(function(a, b) {{ return a.dateObj - b.dateObj; }});

        svg.append('path')
            .datum(sorted)
            .attr('fill', 'none')
            .attr('stroke', color(domain))
            .attr('stroke-width', 2.5)
            .attr('stroke-opacity', 0.85)
            .attr('d', line);

        // Data points
        svg.selectAll('.dot-' + domain.replace(/[^a-zA-Z0-9]/g, '_'))
            .data(sorted)
            .enter()
            .append('circle')
            .attr('cx', function(d) {{ return x(d.dateObj); }})
            .attr('cy', function(d) {{ return y(d.position); }})
            .attr('r', 4)
            .attr('fill', color(domain))
            .attr('stroke', '#0f1117')
            .attr('stroke-width', 1.5)
            .style('cursor', 'pointer')
            .on('mouseover', function(event, d) {{
                var domainSpan = document.createElement('strong');
                domainSpan.textContent = d.domain;
                var infoText = document.createTextNode(
                    d.date + ' -- Position #' + d.position
                );
                tooltip.textContent = '';
                tooltip.appendChild(domainSpan);
                tooltip.appendChild(document.createElement('br'));
                tooltip.appendChild(infoText);
                tooltip.style.opacity = 1;
                tooltip.style.left = (event.clientX + 12) + 'px';
                tooltip.style.top = (event.clientY - 10) + 'px';
            }})
            .on('mouseout', function() {{
                tooltip.style.opacity = 0;
            }});
    }});
}})();
"""


# ---------------------------------------------------------------------------
# JavaScript: table sorting
# ---------------------------------------------------------------------------

def _table_js() -> str:
    """Vanilla JS for sortable tables."""
    return """
document.querySelectorAll('.sortable th[data-sort]').forEach(function(th) {
    th.addEventListener('click', function() {
        var table = th.closest('table');
        var tbody = table.querySelector('tbody');
        var rows = Array.from(tbody.querySelectorAll('tr'));
        var idx = Array.from(th.parentElement.children).indexOf(th);
        var type = th.getAttribute('data-sort');
        var asc = th.classList.contains('sort-asc');

        th.parentElement.querySelectorAll('th').forEach(function(h) {
            h.classList.remove('sort-asc', 'sort-desc');
        });

        rows.sort(function(a, b) {
            var va = a.children[idx].textContent.trim();
            var vb = b.children[idx].textContent.trim();
            if (type === 'number') {
                va = parseFloat(va) || 0;
                vb = parseFloat(vb) || 0;
            }
            if (va < vb) return asc ? 1 : -1;
            if (va > vb) return asc ? -1 : 1;
            return 0;
        });

        th.classList.add(asc ? 'sort-desc' : 'sort-asc');
        rows.forEach(function(row) { tbody.appendChild(row); });
    });
});
"""
