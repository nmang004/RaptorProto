"""Generate self-contained HTML report for entity analysis."""

from __future__ import annotations

from html import escape as _esc
from typing import Any
from urllib.parse import urlparse
from collections import Counter


def generate_html_report(
    entity_results: list[dict[str, Any]],
    sdi_scores: list[dict[str, Any]] | None,
    comparison: list[dict[str, Any]] | None,
    domain: str,
) -> str:
    """Generate a self-contained HTML entity analysis report.

    Args:
        entity_results: Per-page NER results from process_pages().
        sdi_scores: SDI scores from compute_sdi_scores(), or None.
        comparison: Gap analysis from compare_silos(), or None.
        domain: Site domain for display.

    Returns:
        Complete HTML string.
    """
    if not entity_results:
        return _empty_report(domain)

    # Build tab contents
    overview_html = _overview_section(entity_results, domain)
    sdi_html = _sdi_section(sdi_scores) if sdi_scores else ""
    heatmap_html = _heatmap_section(entity_results)
    gaps_html = _gaps_section(comparison) if comparison else ""
    frequency_html = _frequency_section(entity_results)

    # Tab definitions: (id, label, badge_count_or_none, content)
    tabs = [
        ("overview", "Overview", None, overview_html),
    ]
    if sdi_scores:
        tabs.append(("sdi", "SDI", len(sdi_scores), sdi_html))
    tabs.append(("heatmap", "Heatmap", None, heatmap_html))
    if comparison:
        tabs.append(("gaps", "Gaps", len(comparison), gaps_html))
    tabs.append(("entities", "Entities", None, frequency_html))

    # Build tab bar
    tab_buttons = ""
    tab_panels = ""
    for i, (tid, label, badge, content) in enumerate(tabs):
        active = " active" if i == 0 else ""
        badge_html = f' <span class="tab-badge">{badge}</span>' if badge else ""
        tab_buttons += f'<div class="tab{active}" onclick="switchTab(\'{tid}\', this)">{_esc(label)}{badge_html}</div>\n'
        tab_panels += f'<div id="tab-{tid}" class="tab-content{active}">{content}</div>\n'

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<meta name="generator" content="Raptor v0.1.0">
<title>Raptor Entity Report &mdash; {_esc(domain)}</title>
<style>
{_css()}
</style>
</head>
<body>
<div class="container">
    <div class="header">
        <h1>Raptor Entity Report</h1>
        <div class="meta">{_esc(domain)} &middot; {len(entity_results)} pages analyzed</div>
    </div>
    <div class="tab-bar">
        {tab_buttons}
    </div>
    {tab_panels}
</div>
<script>
{_js()}
</script>
</body>
</html>"""


def _overview_section(results: list[dict[str, Any]], domain: str) -> str:
    """Domain overview with key metrics."""
    total_pages = len(results)
    total_entities = sum(r["total_entities"] for r in results)
    total_unique = sum(r["unique_entity_count"] for r in results)
    avg_entities = round(total_entities / total_pages, 1) if total_pages else 0

    # Entity type distribution
    type_counts: Counter = Counter()
    for r in results:
        for label, count in r.get("entity_counts", {}).items():
            type_counts[label] += count

    top_types = type_counts.most_common(6)
    type_bars = ""
    max_count = top_types[0][1] if top_types else 1
    for label, count in top_types:
        pct = count / max_count * 100
        type_bars += (
            f'<div class="bar-row">'
            f'<span class="bar-label">{_esc(label)}</span>'
            f'<div class="bar-track"><div class="bar-fill" style="width:{pct:.0f}%"></div></div>'
            f'<span class="bar-value">{count}</span>'
            f'</div>'
        )

    return f"""
    <div class="section">
        <div class="section-title">Overview</div>
        <div class="cards">
            <div class="card">
                <div class="label">Pages Analyzed</div>
                <div class="value cyan">{total_pages}</div>
            </div>
            <div class="card">
                <div class="label">Total Entities</div>
                <div class="value green">{total_entities}</div>
            </div>
            <div class="card">
                <div class="label">Unique Entities</div>
                <div class="value">{total_unique}</div>
            </div>
            <div class="card">
                <div class="label">Avg per Page</div>
                <div class="value">{avg_entities}</div>
            </div>
        </div>
        <div class="chart-box" style="margin-top:1.5rem;">
            <h3>Entity Type Distribution</h3>
            {type_bars}
        </div>
    </div>"""


def _sdi_section(scores: list[dict[str, Any]]) -> str:
    """SDI leaderboard table."""
    rows = ""
    for s in scores:
        rating = s["rating"]
        color_class = {"high": "green", "medium": "yellow", "low": "red"}.get(rating, "")
        path = urlparse(s["url"]).path or "/"
        if len(path) > 60:
            path = path[:57] + "..."
        rows += (
            f'<tr class="sdi-{rating}">'
            f'<td title="{_esc(s["url"])}">{_esc(path)}</td>'
            f'<td class="num">{s["word_count"]}</td>'
            f'<td class="num">{s["total_entities"]}</td>'
            f'<td class="num {color_class}">{s["sdi"]:.4f}</td>'
            f'<td><span class="badge badge-{rating}">{rating}</span></td>'
            f'</tr>'
        )

    controls = (
        '<div class="table-controls">'
        '<input type="text" class="search-input" id="sdi-search" '
        'placeholder="Filter by URL..." oninput="filterTable(\'sdi-table\', this.value, 0)">'
        '<div class="pagination" id="sdi-pagination"></div>'
        '</div>'
    )

    return f"""
    <div class="section">
        <div class="section-title">Semantic Density Index (SDI)</div>
        <p class="section-desc">SDI = entities / words. Higher density suggests richer topical content.</p>
        {controls}
        <table class="data-table sortable paginated" id="sdi-table" data-page-size="25">
            <thead>
                <tr>
                    <th data-sort="string">Page</th>
                    <th data-sort="number">Words</th>
                    <th data-sort="number">Entities</th>
                    <th data-sort="number">SDI</th>
                    <th data-sort="string">Rating</th>
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
    </div>"""


def _heatmap_section(results: list[dict[str, Any]]) -> str:
    """Entity heatmap grid — pages x categories."""
    # Collect all categories present
    all_categories: set[str] = set()
    for r in results:
        all_categories.update(r.get("entity_counts", {}).keys())
    categories = sorted(all_categories)

    if not categories:
        return ""

    # Find max per category for normalization
    max_per_cat: dict[str, int] = {}
    for cat in categories:
        max_per_cat[cat] = max(
            (r.get("entity_counts", {}).get(cat, 0) for r in results),
            default=1,
        ) or 1

    # Header row
    header_cells = "<th>Page</th>"
    for cat in categories:
        header_cells += f"<th>{_esc(cat)}</th>"

    # Data rows
    rows = ""
    for r in results:
        path = urlparse(r["url"]).path or "/"
        if len(path) > 40:
            path = path[:37] + "..."
        cells = f'<td title="{_esc(r["url"])}">{_esc(path)}</td>'
        for cat in categories:
            count = r.get("entity_counts", {}).get(cat, 0)
            intensity = count / max_per_cat[cat] if max_per_cat[cat] > 0 else 0
            # Map intensity to opacity (0.05 for zero, up to 1.0 for max)
            opacity = 0.05 + intensity * 0.95 if count > 0 else 0
            bg = f"rgba(34, 197, 94, {opacity:.2f})"
            cells += f'<td class="heatmap-cell" style="background:{bg}" title="{cat}: {count}">{count if count > 0 else ""}</td>'
        rows += f"<tr>{cells}</tr>"

    controls = (
        '<div class="table-controls">'
        '<div class="pagination" id="heatmap-pagination"></div>'
        '</div>'
    )

    return f"""
    <div class="section">
        <div class="section-title">Entity Heatmap</div>
        <p class="section-desc">Rows = pages, columns = entity categories. Intensity = count relative to column max.</p>
        {controls}
        <div class="table-scroll">
            <table class="data-table heatmap-table paginated" id="heatmap-table" data-page-size="25">
                <thead><tr>{header_cells}</tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    </div>"""


def _gaps_section(gaps: list[dict[str, Any]]) -> str:
    """Cross-page gap analysis grouped by silo."""
    if not gaps:
        return """
    <div class="section">
        <div class="section-title">Cross-Page Entity Gaps</div>
        <p class="section-desc">No significant entity gaps detected between sibling pages.</p>
    </div>"""

    # Collect unique categories for filter dropdown
    categories = sorted(set(g["gap_category"] for g in gaps))
    cat_options = '<option value="all">All categories</option>'
    for cat in categories:
        cat_count = sum(1 for g in gaps if g["gap_category"] == cat)
        cat_options += f'<option value="{_esc(cat)}">{_esc(cat)} ({cat_count})</option>'

    # Group by silo
    by_silo: dict[str, list[dict[str, Any]]] = {}
    for g in gaps:
        by_silo.setdefault(g["silo"], []).append(g)

    silo_sections = ""
    for silo, silo_gaps in sorted(by_silo.items()):
        gap_rows = ""
        for g in silo_gaps:
            path = g.get("url_path", "")
            gap_rows += (
                f'<div class="gap-item" data-category="{_esc(g["gap_category"])}">'
                f'<span class="gap-category">{_esc(g["gap_category"])}</span>'
                f'<span class="gap-page" title="{_esc(g["url"])}">{_esc(path)}</span>'
                f'<span class="gap-stat">{g["page_count"]} vs avg {g["silo_avg"]}</span>'
                f'<div class="gap-rec">{_esc(g["recommendation"])}</div>'
                f'</div>'
            )

        # Note: "collapsed" class by default
        silo_sections += f"""
        <div class="silo-group collapsed" data-silo="{_esc(silo)}">
            <div class="silo-header" onclick="this.parentElement.classList.toggle('collapsed')">
                <span class="silo-toggle">&#9660;</span>
                <span class="silo-name">/{_esc(silo)}</span>
                <span class="silo-count">{len(silo_gaps)} gaps</span>
            </div>
            <div class="silo-body">{gap_rows}</div>
        </div>"""

    by_silo_count = len(by_silo)

    return f"""
    <div class="section">
        <div class="section-title">Cross-Page Entity Gaps</div>
        <p class="section-desc">Pages with significantly fewer entities than their silo siblings (&lt;50% of average). {len(gaps)} gaps across {by_silo_count} silos.</p>
        <div class="table-controls">
            <select class="category-filter" id="gap-category-filter" onchange="filterGaps(this.value)">
                {cat_options}
            </select>
            <button class="expand-all-btn" onclick="toggleAllSilos()">Expand All</button>
        </div>
        <div id="gaps-container">
            {silo_sections}
        </div>
    </div>"""


def _frequency_section(results: list[dict[str, Any]]) -> str:
    """Top 50 most frequent entities across all pages."""
    entity_freq: Counter = Counter()
    entity_pages: dict[str, set[str]] = {}

    for r in results:
        seen_in_page: set[str] = set()
        for e in r.get("entities", []):
            key = f"{e['text'].lower()}|{e['label']}"
            entity_freq[key] += 1
            if key not in seen_in_page:
                entity_pages.setdefault(key, set()).add(r["url"])
                seen_in_page.add(key)

    top_50 = entity_freq.most_common(50)
    rows = ""
    for key, count in top_50:
        text, label = key.rsplit("|", 1)
        page_count = len(entity_pages.get(key, set()))
        rows += (
            f'<tr>'
            f'<td>{_esc(text)}</td>'
            f'<td><span class="badge badge-label">{_esc(label)}</span></td>'
            f'<td class="num">{count}</td>'
            f'<td class="num">{page_count}</td>'
            f'</tr>'
        )

    controls = (
        '<div class="table-controls">'
        '<input type="text" class="search-input" id="freq-search" '
        'placeholder="Search entities..." oninput="filterTable(\'freq-table\', this.value, 0)">'
        '</div>'
    )

    return f"""
    <div class="section">
        <div class="section-title">Entity Frequency</div>
        <p class="section-desc">Most common entities across all analyzed pages (top 50).</p>
        {controls}
        <table class="data-table sortable" id="freq-table">
            <thead>
                <tr>
                    <th data-sort="string">Entity</th>
                    <th data-sort="string">Type</th>
                    <th data-sort="number">Occurrences</th>
                    <th data-sort="number">Pages</th>
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
    </div>"""


def _empty_report(domain: str) -> str:
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="generator" content="Raptor v0.1.0">
<title>Raptor Entity Report &mdash; {_esc(domain)}</title>
<style>
body {{
    background: #0f1117;
    color: #e2e8f0;
    font-family: 'SF Mono', monospace;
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
    <h2>Raptor Entity Report</h2>
    <p>{_esc(domain)}</p>
    <p>No entity data to display. No pages were analyzed.</p>
</div>
</body>
</html>"""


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

.header { margin-bottom: 2rem; border-bottom: 1px solid var(--border); padding-bottom: 1rem; }
.header h1 { color: var(--accent); font-size: 1.5rem; }
.header .meta { color: var(--text-dim); font-size: 0.85rem; margin-top: 0.25rem; }

.section { margin-bottom: 2.5rem; }
.section-title { font-size: 1.1rem; font-weight: 700; color: var(--accent); margin-bottom: 0.5rem; text-transform: uppercase; letter-spacing: 0.05em; }
.section-desc { color: var(--text-dim); font-size: 0.85rem; margin-bottom: 1rem; }

/* Cards */
.cards { display: grid; grid-template-columns: repeat(4, 1fr); gap: 1rem; }
.card { background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 1rem; text-align: center; }
.card .label { font-size: 0.75rem; color: var(--text-dim); text-transform: uppercase; letter-spacing: 0.05em; }
.card .value { font-size: 1.8rem; font-weight: 700; margin-top: 0.25rem; }
.card .value.cyan { color: var(--cyan); }
.card .value.green { color: var(--green); }

/* Bar chart */
.chart-box { background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 1.25rem; }
.chart-box h3 { font-size: 0.8rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--text-dim); margin-bottom: 1rem; }
.bar-row { display: flex; align-items: center; gap: 0.75rem; margin-bottom: 0.5rem; }
.bar-label { width: 80px; font-size: 0.8rem; color: var(--text-dim); text-align: right; flex-shrink: 0; }
.bar-track { flex: 1; height: 20px; background: var(--surface2); border-radius: 4px; overflow: hidden; }
.bar-fill { height: 100%; background: var(--accent); border-radius: 4px; transition: width 0.3s; }
.bar-value { width: 50px; font-size: 0.8rem; color: var(--text); font-weight: 600; }

/* Tables */
.table-scroll { overflow-x: auto; }
.data-table { width: 100%; border-collapse: collapse; background: var(--surface); border: 1px solid var(--border); border-radius: 8px; overflow: hidden; }
.data-table th { background: var(--surface2); color: var(--text-dim); font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.05em; padding: 0.75rem 1rem; text-align: left; cursor: pointer; user-select: none; white-space: nowrap; }
.data-table th:hover { color: var(--text); }
.data-table td { padding: 0.6rem 1rem; border-top: 1px solid var(--border); font-size: 0.85rem; }
.data-table .num { text-align: right; font-variant-numeric: tabular-nums; }

/* SDI row colors */
.sdi-high td { border-left: 3px solid var(--green); }
.sdi-medium td { border-left: 3px solid var(--yellow); }
.sdi-low td { border-left: 3px solid var(--red); }

/* Heatmap */
.heatmap-table td.heatmap-cell { text-align: center; font-size: 0.8rem; color: #fff; min-width: 50px; }
.heatmap-table th { font-size: 0.7rem; }

/* Badges */
.badge { display: inline-block; padding: 0.15rem 0.5rem; border-radius: 4px; font-size: 0.75rem; font-weight: 600; }
.badge-high { background: rgba(34, 197, 94, 0.2); color: var(--green); }
.badge-medium { background: rgba(245, 158, 11, 0.2); color: var(--yellow); }
.badge-low { background: rgba(239, 68, 68, 0.2); color: var(--red); }
.badge-label { background: rgba(99, 102, 241, 0.2); color: #818cf8; }

/* Gaps */
.silo-group { background: var(--surface); border: 1px solid var(--border); border-radius: 8px; margin-bottom: 0.75rem; overflow: hidden; }
.silo-header { display: flex; align-items: center; gap: 0.75rem; padding: 0.75rem 1rem; cursor: pointer; user-select: none; }
.silo-header:hover { background: var(--surface2); }
.silo-toggle { font-size: 0.7rem; color: var(--text-dim); transition: transform 0.2s; }
.collapsed .silo-toggle { transform: rotate(-90deg); }
.silo-name { font-weight: 600; }
.silo-count { margin-left: auto; color: var(--text-dim); font-size: 0.8rem; }
.silo-body { padding: 0 1rem 0.75rem; }
.collapsed .silo-body { display: none; }
.gap-item { padding: 0.75rem 0; border-top: 1px solid var(--border); display: grid; grid-template-columns: 80px 1fr auto; gap: 0.5rem; align-items: start; }
.gap-item:first-child { border-top: none; }
.gap-category { font-weight: 600; color: var(--cyan); font-size: 0.8rem; }
.gap-page { color: var(--text); font-size: 0.85rem; }
.gap-stat { color: var(--text-dim); font-size: 0.8rem; white-space: nowrap; }
.gap-rec { grid-column: 1 / -1; color: var(--text-dim); font-size: 0.8rem; font-style: italic; margin-top: 0.25rem; }

/* Responsive */
@media (max-width: 768px) {
    .cards { grid-template-columns: repeat(2, 1fr); }
    .gap-item { grid-template-columns: 1fr; }
}

@media print {
    body { background: #fff; color: #333; }
    .silo-header { cursor: default; }
    .collapsed .silo-body { display: block; }
}

/* Tabs */
.tab-bar { display: flex; gap: 0; border-bottom: 2px solid var(--border); margin-bottom: 2rem; position: sticky; top: 0; background: var(--bg); z-index: 100; padding-top: 0.5rem; }
.tab { padding: 0.75rem 1.5rem; cursor: pointer; color: var(--text-dim); font-weight: 600; font-size: 0.9rem; border-bottom: 2px solid transparent; margin-bottom: -2px; transition: all 0.2s; user-select: none; }
.tab:hover { color: var(--text); }
.tab.active { color: var(--accent); border-bottom-color: var(--accent); }
.tab-badge { display: inline-block; background: rgba(34, 197, 94, 0.2); color: var(--accent); font-size: 0.7rem; padding: 0.1rem 0.4rem; border-radius: 8px; margin-left: 0.4rem; }
.tab-content { display: none; }
.tab-content.active { display: block; }

/* Table controls */
.table-controls { display: flex; align-items: center; justify-content: space-between; gap: 1rem; margin-bottom: 1rem; flex-wrap: wrap; }
.search-input { background: var(--surface); border: 1px solid var(--border); border-radius: 6px; padding: 0.5rem 0.75rem; color: var(--text); font-size: 0.85rem; font-family: inherit; width: 260px; outline: none; }
.search-input:focus { border-color: var(--accent); }
.search-input::placeholder { color: var(--text-dim); }
.pagination { display: flex; gap: 0.5rem; align-items: center; }
.pagination button { padding: 0.35rem 0.75rem; background: var(--surface); border: 1px solid var(--border); border-radius: 4px; color: var(--text); cursor: pointer; font-size: 0.8rem; font-family: inherit; }
.pagination button:hover { background: var(--surface2); }
.page-info { font-size: 0.8rem; color: var(--text-dim); }

/* Gap controls */
.category-filter { background: var(--surface); border: 1px solid var(--border); border-radius: 6px; padding: 0.5rem 0.75rem; color: var(--text); font-size: 0.85rem; font-family: inherit; outline: none; cursor: pointer; }
.category-filter:focus { border-color: var(--accent); }
.expand-all-btn { padding: 0.4rem 0.8rem; background: var(--surface); border: 1px solid var(--border); border-radius: 4px; color: var(--text); cursor: pointer; font-size: 0.8rem; font-family: inherit; }
.expand-all-btn:hover { background: var(--surface2); }
"""


def _js() -> str:
    return """
// Tab switching
function switchTab(name, el) {
    document.querySelectorAll('.tab-content').forEach(function(c) { c.classList.remove('active'); });
    document.querySelectorAll('.tab').forEach(function(t) { t.classList.remove('active'); });
    document.getElementById('tab-' + name).classList.add('active');
    el.classList.add('active');
}

// Table search filter
function filterTable(tableId, query, colIdx) {
    var table = document.getElementById(tableId);
    var rows = table.querySelectorAll('tbody tr');
    var q = query.toLowerCase();
    rows.forEach(function(row) {
        var text = row.children[colIdx].textContent.toLowerCase();
        row.style.display = text.indexOf(q) >= 0 ? '' : 'none';
    });
    // Re-paginate after filter
    if (table.classList.contains('paginated')) {
        paginate(tableId, 1);
    }
}

// Pagination
function paginate(tableId, page) {
    var table = document.getElementById(tableId);
    var pageSize = parseInt(table.getAttribute('data-page-size')) || 25;
    var rows = Array.from(table.querySelectorAll('tbody tr')).filter(function(r) { return r.style.display !== 'none'; });
    var totalPages = Math.ceil(rows.length / pageSize) || 1;
    if (page < 1) page = 1;
    if (page > totalPages) page = totalPages;
    table.setAttribute('data-current-page', page);

    rows.forEach(function(row, i) {
        row.style.display = (i >= (page - 1) * pageSize && i < page * pageSize) ? '' : 'none';
    });

    // Update pagination controls
    var pag = document.getElementById(tableId.replace('-table', '') + '-pagination');
    if (!pag) return;
    pag.innerHTML = '';
    if (totalPages <= 1) return;

    var info = document.createElement('span');
    info.className = 'page-info';
    info.textContent = 'Page ' + page + ' of ' + totalPages + ' (' + rows.length + ' rows)';
    pag.appendChild(info);

    if (page > 1) {
        var prev = document.createElement('button');
        prev.textContent = 'Prev';
        prev.onclick = function() { paginate(tableId, page - 1); };
        pag.appendChild(prev);
    }
    if (page < totalPages) {
        var next = document.createElement('button');
        next.textContent = 'Next';
        next.onclick = function() { paginate(tableId, page + 1); };
        pag.appendChild(next);
    }
}

// Init pagination on load
document.addEventListener('DOMContentLoaded', function() {
    document.querySelectorAll('.paginated').forEach(function(table) {
        paginate(table.id, 1);
    });
});

// Gap category filter
function filterGaps(category) {
    document.querySelectorAll('.gap-item').forEach(function(item) {
        if (category === 'all' || item.getAttribute('data-category') === category) {
            item.style.display = '';
        } else {
            item.style.display = 'none';
        }
    });
    // Update silo counts and hide empty silos
    document.querySelectorAll('.silo-group').forEach(function(group) {
        var visible = group.querySelectorAll('.gap-item:not([style*="display: none"])').length;
        var countEl = group.querySelector('.silo-count');
        countEl.textContent = visible + ' gaps';
        group.style.display = visible > 0 ? '' : 'none';
    });
}

// Expand/collapse all silos
function toggleAllSilos() {
    var groups = document.querySelectorAll('.silo-group');
    var btn = document.querySelector('.expand-all-btn');
    var allExpanded = Array.from(groups).every(function(g) { return !g.classList.contains('collapsed'); });
    groups.forEach(function(g) {
        if (allExpanded) {
            g.classList.add('collapsed');
        } else {
            g.classList.remove('collapsed');
        }
    });
    btn.textContent = allExpanded ? 'Expand All' : 'Collapse All';
}

// Table sorting
document.querySelectorAll('.sortable th[data-sort]').forEach(function(th) {
    th.addEventListener('click', function() {
        var table = th.closest('table');
        var tbody = table.querySelector('tbody');
        var rows = Array.from(tbody.querySelectorAll('tr'));
        var idx = Array.from(th.parentElement.children).indexOf(th);
        var type = th.getAttribute('data-sort');
        var asc = th.classList.contains('sort-asc');

        // Reset sort indicators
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
