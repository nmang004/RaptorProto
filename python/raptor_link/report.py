"""Generate self-contained HTML report with D3.js force-directed graph."""

from __future__ import annotations

import json
from typing import Any
from urllib.parse import urlparse

import networkx as nx


# Silo color palette — 12 distinct colors for dark background
SILO_COLORS = [
    "#22c55e",  # green
    "#3b82f6",  # blue
    "#f59e0b",  # amber
    "#ef4444",  # red
    "#a855f7",  # purple
    "#06b6d4",  # cyan
    "#f97316",  # orange
    "#ec4899",  # pink
    "#14b8a6",  # teal
    "#8b5cf6",  # violet
    "#84cc16",  # lime
    "#6366f1",  # indigo
]


def _build_graph_json(
    graph: nx.DiGraph,
    color_by: str,
) -> tuple[str, dict[str, str]]:
    """Convert networkx graph to D3-compatible JSON."""
    silos = sorted(set(
        graph.nodes[n].get("silo", "root") for n in graph.nodes()
    ))
    silo_color_map = {
        silo: SILO_COLORS[i % len(SILO_COLORS)]
        for i, silo in enumerate(silos)
    }

    in_degrees = dict(graph.in_degree())
    out_degrees = dict(graph.out_degree())
    max_in = max(in_degrees.values()) if in_degrees else 1

    nodes = []
    for node in graph.nodes():
        attrs = graph.nodes[node]
        in_deg = in_degrees.get(node, 0)
        out_deg = out_degrees.get(node, 0)

        radius = 5 + (in_deg / max(max_in, 1)) * 25

        silo = attrs.get("silo", "root")
        if color_by == "silo":
            color = silo_color_map.get(silo, "#888888")
        elif color_by == "depth":
            depth = attrs.get("depth", 0)
            t = min(depth / 5.0, 1.0)
            r = int(34 * (1 - t) + 30 * t)
            g = int(197 * (1 - t) + 58 * t)
            b = int(94 * (1 - t) + 246 * t)
            color = f"rgb({r},{g},{b})"
        elif color_by == "status":
            status = attrs.get("status", 200)
            if 200 <= status < 300:
                color = "#22c55e"
            elif 300 <= status < 400:
                color = "#f59e0b"
            elif 400 <= status < 500:
                color = "#ef4444"
            else:
                color = "#dc2626"
        elif color_by == "word_count":
            wc = attrs.get("word_count", 0)
            t = min(wc / 1500.0, 1.0)
            r = int(239 * (1 - t) + 34 * t)
            g = int(68 * (1 - t) + 197 * t)
            b = int(68 * (1 - t) + 94 * t)
            color = f"rgb({r},{g},{b})"
        else:
            color = silo_color_map.get(silo, "#888888")

        parsed = urlparse(node)
        short_url = parsed.path or "/"
        if len(short_url) > 40:
            short_url = short_url[:37] + "..."

        nodes.append({
            "id": node,
            "label": short_url,
            "title": attrs.get("title", ""),
            "silo": silo,
            "depth": attrs.get("depth", 0),
            "status": attrs.get("status", 0),
            "word_count": attrs.get("word_count", 0),
            "in_degree": in_deg,
            "out_degree": out_deg,
            "radius": round(radius, 1),
            "color": color,
            "is_orphan": in_deg == 0 and attrs.get("depth", 0) > 0,
            "is_hub": out_deg >= (max(out_degrees.values()) * 0.5 if out_degrees else 0),
        })

    links = []
    for source, target in graph.edges():
        attrs = graph.edges[source, target]
        links.append({
            "source": source,
            "target": target,
            "anchor": attrs.get("anchor", ""),
        })

    data = {"nodes": nodes, "links": links}
    return json.dumps(data, indent=None), silo_color_map


def generate_html_report(
    graph: nx.DiGraph,
    stats: dict[str, Any],
    domain: str,
    color_by: str,
) -> str:
    """Generate a self-contained HTML report with D3 force-directed graph."""
    if graph.number_of_nodes() == 0:
        return _empty_report_html(domain)

    graph_json, silo_color_map = _build_graph_json(graph, color_by)
    sidebar_html = _build_sidebar_html(stats, silo_color_map, color_by)

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<meta name="generator" content="Raptor v0.1.0">
<title>Raptor Link Graph &mdash; {_esc(domain)}</title>
<style>
{_css()}
</style>
</head>
<body>
<div class="header">
    <h1>&#129430; Raptor Link Graph</h1>
    <span class="domain">{_esc(domain)}</span>
    <span class="meta">{stats['total_nodes']} pages &middot; {stats['total_edges']} links &middot; colored by {color_by}</span>
</div>
<div class="container">
    <div class="sidebar" id="sidebar">
        {sidebar_html}
    </div>
    <div class="graph-area" id="graph-area">
        <div class="search-bar">
            <input type="text" id="search" placeholder="Search URLs... (press /)" autocomplete="off">
        </div>
        <svg id="graph"></svg>
        <div class="tooltip" id="tooltip"></div>
    </div>
</div>
<script>
{_d3_inline_source()}
</script>
<script>
{_graph_js(graph_json)}
</script>
</body>
</html>"""


def _esc(text: str) -> str:
    """HTML-escape a string."""
    return (
        text.replace("&", "&amp;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
        .replace('"', "&quot;")
    )


def _css() -> str:
    return """
* { margin: 0; padding: 0; box-sizing: border-box; }

body {
    background: #0f1117;
    color: #e2e8f0;
    font-family: 'SF Mono', 'Cascadia Code', 'Fira Code', 'Consolas', monospace;
    overflow: hidden;
    height: 100vh;
}

.header {
    background: #161822;
    border-bottom: 1px solid #2d3348;
    padding: 12px 20px;
    display: flex;
    align-items: center;
    gap: 16px;
}

.header h1 {
    font-size: 18px;
    font-weight: 700;
    color: #22c55e;
    white-space: nowrap;
}

.header .domain {
    font-size: 14px;
    color: #94a3b8;
    border-left: 1px solid #2d3348;
    padding-left: 16px;
}

.header .meta {
    font-size: 12px;
    color: #64748b;
    margin-left: auto;
}

.container {
    display: flex;
    height: calc(100vh - 52px);
}

.sidebar {
    width: 300px;
    min-width: 300px;
    background: #161822;
    border-right: 1px solid #2d3348;
    overflow-y: auto;
    padding: 16px;
    font-size: 13px;
}

.sidebar h2 {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 1px;
    color: #64748b;
    margin-bottom: 8px;
    margin-top: 16px;
}

.sidebar h2:first-child { margin-top: 0; }

.stat-row {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
    border-bottom: 1px solid #1e2235;
}

.stat-row .label { color: #94a3b8; }
.stat-row .value { color: #e2e8f0; font-weight: 600; }

.page-list {
    list-style: none;
    margin-top: 4px;
}

.page-list li {
    padding: 3px 0;
    font-size: 12px;
    color: #94a3b8;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}

.page-list li:hover { color: #22c55e; }
.page-list li.orphan { color: #ef4444; }
.page-list li.hub { color: #f59e0b; }

.legend-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 0;
    font-size: 12px;
}

.legend-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex-shrink: 0;
}

.graph-area {
    flex: 1;
    position: relative;
    overflow: hidden;
}

.search-bar {
    position: absolute;
    top: 12px;
    left: 12px;
    z-index: 10;
}

.search-bar input {
    background: #1e2235;
    border: 1px solid #2d3348;
    color: #e2e8f0;
    padding: 6px 12px;
    border-radius: 6px;
    font-family: inherit;
    font-size: 13px;
    width: 260px;
    outline: none;
}

.search-bar input:focus { border-color: #22c55e; }

svg {
    width: 100%;
    height: 100%;
    cursor: grab;
}

svg:active { cursor: grabbing; }

.link {
    stroke: #2d3348;
    stroke-opacity: 0.3;
    fill: none;
}

.link.highlighted {
    stroke-opacity: 0.9;
    stroke-width: 2px;
}

.node { cursor: pointer; }

.node circle {
    stroke: none;
    stroke-width: 0;
    transition: stroke-width 0.15s;
}

.node circle.orphan-ring {
    stroke: #ef4444;
    stroke-width: 3px;
    animation: pulse 2s ease-in-out infinite;
}

.node circle.hub-ring {
    stroke: #f59e0b;
    stroke-width: 2px;
}

.node.dimmed circle { opacity: 0.15; }
.link.dimmed { stroke-opacity: 0.05; }

.node-label {
    font-size: 10px;
    fill: #94a3b8;
    pointer-events: none;
    display: none;
}

.node:hover .node-label,
.node.selected .node-label,
.node.search-match .node-label {
    display: block;
}

.node.search-match circle {
    stroke: #ffffff;
    stroke-width: 3px;
}

@keyframes pulse {
    0%, 100% { stroke-opacity: 1; }
    50% { stroke-opacity: 0.3; }
}

.tooltip {
    position: absolute;
    display: none;
    background: #1e2235;
    border: 1px solid #2d3348;
    border-radius: 8px;
    padding: 10px 14px;
    font-size: 12px;
    pointer-events: none;
    z-index: 100;
    max-width: 380px;
    box-shadow: 0 4px 12px rgba(0,0,0,0.4);
}

.tooltip .tt-url {
    color: #22c55e;
    font-weight: 600;
    word-break: break-all;
}

.tooltip .tt-title {
    color: #e2e8f0;
    margin-top: 4px;
}

.tooltip .tt-stats {
    color: #94a3b8;
    margin-top: 6px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px 12px;
}

@media (max-width: 768px) {
    .sidebar { display: none; }
}
"""


def _d3_inline_source() -> str:
    """Return D3.js v7 CDN loader.

    Loads D3 from CDN on first open. For fully offline reports, replace the
    script.src URL below with the full contents of d3.v7.min.js (~280KB)
    pasted directly as inline JavaScript.
    """
    return """
// D3.js CDN loader with offline fallback message
(function() {
    if (typeof d3 !== 'undefined') return;

    var script = document.createElement('script');
    script.src = 'https://d3js.org/d3.v7.min.js';
    script.onload = function() {
        if (typeof initGraph === 'function') initGraph();
    };
    script.onerror = function() {
        document.getElementById('graph-area').innerHTML =
            '<div style="padding:40px;color:#ef4444;text-align:center;">' +
            '<h2>D3.js failed to load</h2>' +
            '<p style="color:#94a3b8;margin-top:8px;">This report requires internet access on first open to load D3.js.</p>' +
            '<p style="color:#64748b;margin-top:4px;">For fully offline reports, rebuild with embedded D3 source.</p>' +
            '</div>';
    };
    document.head.appendChild(script);
})();
"""


def _graph_js(graph_json: str) -> str:
    return f"""
var graphData = {graph_json};

function initGraph() {{
    var container = document.getElementById('graph-area');
    var svg = d3.select('#graph');
    var width = container.clientWidth;
    var height = container.clientHeight;

    svg.attr('viewBox', [0, 0, width, height]);

    // Arrowhead marker
    svg.append('defs').append('marker')
        .attr('id', 'arrow')
        .attr('viewBox', '0 -5 10 10')
        .attr('refX', 20)
        .attr('refY', 0)
        .attr('markerWidth', 6)
        .attr('markerHeight', 6)
        .attr('orient', 'auto')
        .append('path')
        .attr('d', 'M0,-5L10,0L0,5')
        .attr('fill', '#2d3348');

    // Zoom behavior
    var zoomGroup = svg.append('g');
    var zoom = d3.zoom()
        .scaleExtent([0.1, 8])
        .on('zoom', function(event) {{
            zoomGroup.attr('transform', event.transform);
        }});
    svg.call(zoom);

    // Force simulation
    var simulation = d3.forceSimulation(graphData.nodes)
        .force('link', d3.forceLink(graphData.links).id(function(d) {{ return d.id; }}).distance(80))
        .force('charge', d3.forceManyBody().strength(-200))
        .force('center', d3.forceCenter(width / 2, height / 2))
        .force('collision', d3.forceCollide().radius(function(d) {{ return d.radius + 2; }}));

    // Links
    var link = zoomGroup.append('g')
        .selectAll('line')
        .data(graphData.links)
        .join('line')
        .attr('class', 'link')
        .attr('marker-end', 'url(#arrow)');

    // Nodes
    var node = zoomGroup.append('g')
        .selectAll('g')
        .data(graphData.nodes)
        .join('g')
        .attr('class', 'node')
        .call(d3.drag()
            .on('start', dragStart)
            .on('drag', dragging)
            .on('end', dragEnd));

    // Node circles
    node.append('circle')
        .attr('r', function(d) {{ return d.radius; }})
        .attr('fill', function(d) {{ return d.color; }})
        .attr('class', function(d) {{
            if (d.is_orphan) return 'orphan-ring';
            if (d.is_hub) return 'hub-ring';
            return '';
        }});

    // Node labels
    node.append('text')
        .attr('class', 'node-label')
        .attr('dx', function(d) {{ return d.radius + 4; }})
        .attr('dy', 4)
        .text(function(d) {{ return d.label; }});

    // Tooltip
    var tooltip = document.getElementById('tooltip');

    node.on('mouseover', function(event, d) {{
        tooltip.style.display = 'block';
        tooltip.innerHTML =
            '<div class="tt-url">' + escHtml(d.id) + '</div>' +
            (d.title ? '<div class="tt-title">' + escHtml(d.title) + '</div>' : '') +
            '<div class="tt-stats">' +
            '<span>Inbound: ' + d.in_degree + '</span>' +
            '<span>Outbound: ' + d.out_degree + '</span>' +
            '<span>Depth: ' + d.depth + '</span>' +
            '<span>Words: ' + d.word_count + '</span>' +
            '<span>Status: ' + d.status + '</span>' +
            '<span>Silo: ' + escHtml(d.silo) + '</span>' +
            '</div>';
    }})
    .on('mousemove', function(event) {{
        var x = event.clientX + 12;
        var y = event.clientY - 12;
        if (x + 380 > window.innerWidth) x = event.clientX - 392;
        if (y + 150 > window.innerHeight) y = event.clientY - 162;
        tooltip.style.left = x + 'px';
        tooltip.style.top = y + 'px';
    }})
    .on('mouseout', function() {{
        tooltip.style.display = 'none';
    }});

    // Click to highlight neighbors
    var selectedNode = null;

    node.on('click', function(event, d) {{
        event.stopPropagation();
        if (selectedNode === d.id) {{
            selectedNode = null;
            node.classed('dimmed', false).classed('selected', false);
            link.classed('dimmed', false).classed('highlighted', false);
            return;
        }}
        selectedNode = d.id;
        var neighbors = new Set();
        neighbors.add(d.id);
        graphData.links.forEach(function(l) {{
            var src = typeof l.source === 'object' ? l.source.id : l.source;
            var tgt = typeof l.target === 'object' ? l.target.id : l.target;
            if (src === d.id) neighbors.add(tgt);
            if (tgt === d.id) neighbors.add(src);
        }});

        node.classed('dimmed', function(n) {{ return !neighbors.has(n.id); }});
        node.classed('selected', function(n) {{ return n.id === d.id; }});
        link.classed('dimmed', function(l) {{
            var src = typeof l.source === 'object' ? l.source.id : l.source;
            var tgt = typeof l.target === 'object' ? l.target.id : l.target;
            return src !== d.id && tgt !== d.id;
        }});
        link.classed('highlighted', function(l) {{
            var src = typeof l.source === 'object' ? l.source.id : l.source;
            var tgt = typeof l.target === 'object' ? l.target.id : l.target;
            return src === d.id || tgt === d.id;
        }});
    }});

    // Click background to deselect
    svg.on('click', function() {{
        selectedNode = null;
        node.classed('dimmed', false).classed('selected', false);
        link.classed('dimmed', false).classed('highlighted', false);
    }});

    // Search
    var searchInput = document.getElementById('search');
    searchInput.addEventListener('input', function() {{
        var query = this.value.toLowerCase();
        node.classed('search-match', function(d) {{
            if (!query) return false;
            return d.id.toLowerCase().includes(query) ||
                   (d.title && d.title.toLowerCase().includes(query));
        }});
    }});

    // Keyboard shortcuts
    document.addEventListener('keydown', function(e) {{
        if (e.key === '/') {{
            e.preventDefault();
            searchInput.focus();
        }}
        if (e.key === 'Escape') {{
            searchInput.value = '';
            searchInput.blur();
            selectedNode = null;
            node.classed('dimmed', false).classed('selected', false).classed('search-match', false);
            link.classed('dimmed', false).classed('highlighted', false);
        }}
    }});

    // Sidebar page list click -> highlight in graph
    document.querySelectorAll('.page-list li[data-url]').forEach(function(li) {{
        li.addEventListener('click', function() {{
            var url = this.getAttribute('data-url');
            var targetNode = graphData.nodes.find(function(n) {{ return n.id === url; }});
            if (targetNode) {{
                var transform = d3.zoomTransform(svg.node());
                var x = targetNode.x;
                var y = targetNode.y;
                svg.transition().duration(500).call(
                    zoom.transform,
                    d3.zoomIdentity
                        .translate(width / 2, height / 2)
                        .scale(transform.k)
                        .translate(-x, -y)
                );
            }}
        }});
    }});

    // Tick
    simulation.on('tick', function() {{
        link
            .attr('x1', function(d) {{ return d.source.x; }})
            .attr('y1', function(d) {{ return d.source.y; }})
            .attr('x2', function(d) {{ return d.target.x; }})
            .attr('y2', function(d) {{ return d.target.y; }});
        node.attr('transform', function(d) {{ return 'translate(' + d.x + ',' + d.y + ')'; }});
    }});

    // Drag functions
    function dragStart(event, d) {{
        if (!event.active) simulation.alphaTarget(0.3).restart();
        d.fx = d.x;
        d.fy = d.y;
    }}
    function dragging(event, d) {{
        d.fx = event.x;
        d.fy = event.y;
    }}
    function dragEnd(event, d) {{
        if (!event.active) simulation.alphaTarget(0);
        d.fx = null;
        d.fy = null;
    }}

    function escHtml(s) {{
        var div = document.createElement('div');
        div.textContent = s;
        return div.innerHTML;
    }}

    // Resize handler
    window.addEventListener('resize', function() {{
        width = container.clientWidth;
        height = container.clientHeight;
        svg.attr('viewBox', [0, 0, width, height]);
        simulation.force('center', d3.forceCenter(width / 2, height / 2));
        simulation.alpha(0.3).restart();
    }});
}}

// If D3 is already loaded, init immediately
if (typeof d3 !== 'undefined') initGraph();
"""


def _build_sidebar_html(
    stats: dict[str, Any],
    silo_color_map: dict[str, str],
    color_by: str,
) -> str:
    parts = []

    # Overview stats
    parts.append('<h2>Overview</h2>')
    stats_rows = [
        ("Nodes", stats["total_nodes"]),
        ("Edges", stats["total_edges"]),
        ("Components", stats["components"]),
        ("Avg links/page", stats["avg_links_per_page"]),
        ("Orphan pages", len(stats["orphan_pages"])),
        ("Hub pages", len(stats["hub_pages"])),
    ]
    for label, value in stats_rows:
        parts.append(
            f'<div class="stat-row">'
            f'<span class="label">{label}</span>'
            f'<span class="value">{value}</span>'
            f'</div>'
        )

    # Legend
    if color_by == "silo" and silo_color_map:
        parts.append('<h2>Silos</h2>')
        silo_counts = stats.get("silo_counts", {})
        for silo, color in sorted(silo_color_map.items()):
            count = silo_counts.get(silo, 0)
            parts.append(
                f'<div class="legend-item">'
                f'<span class="legend-dot" style="background:{color}"></span>'
                f'{_esc(silo)} ({count})'
                f'</div>'
            )
    elif color_by == "depth":
        parts.append('<h2>Color Scale</h2>')
        parts.append('<div class="legend-item" style="color:#94a3b8">Bright green = depth 0 &rarr; Blue = depth 5+</div>')
    elif color_by == "status":
        parts.append('<h2>Status Colors</h2>')
        for label, color in [("2xx OK", "#22c55e"), ("3xx Redirect", "#f59e0b"), ("4xx Error", "#ef4444"), ("5xx Server", "#dc2626")]:
            parts.append(
                f'<div class="legend-item">'
                f'<span class="legend-dot" style="background:{color}"></span>'
                f'{label}'
                f'</div>'
            )
    elif color_by == "word_count":
        parts.append('<h2>Color Scale</h2>')
        parts.append('<div class="legend-item" style="color:#94a3b8">Red = thin (0 words) &rarr; Green = rich (1500+)</div>')

    # Most linked pages
    parts.append('<h2>Most Linked (Inbound)</h2>')
    parts.append('<ul class="page-list">')
    for url, count in stats.get("most_linked", [])[:10]:
        parsed = urlparse(url)
        short = parsed.path or "/"
        parts.append(
            f'<li data-url="{_esc(url)}" title="{_esc(url)}">'
            f'{_esc(short)} <span style="color:#64748b">({count})</span></li>'
        )
    parts.append('</ul>')

    # Orphan pages
    if stats.get("orphan_pages"):
        parts.append('<h2>Orphan Pages</h2>')
        parts.append('<ul class="page-list">')
        for url in stats["orphan_pages"][:20]:
            parsed = urlparse(url)
            short = parsed.path or "/"
            parts.append(
                f'<li class="orphan" data-url="{_esc(url)}" title="{_esc(url)}">'
                f'{_esc(short)}</li>'
            )
        parts.append('</ul>')

    # Hub pages
    if stats.get("hub_pages"):
        parts.append('<h2>Hub Pages</h2>')
        parts.append('<ul class="page-list">')
        for url in stats["hub_pages"][:10]:
            parsed = urlparse(url)
            short = parsed.path or "/"
            parts.append(
                f'<li class="hub" data-url="{_esc(url)}" title="{_esc(url)}">'
                f'{_esc(short)}</li>'
            )
        parts.append('</ul>')

    # Keyboard shortcuts
    parts.append('<h2>Shortcuts</h2>')
    parts.append('<div style="font-size:11px;color:#64748b;line-height:1.8">')
    parts.append('<kbd style="background:#1e2235;padding:2px 6px;border-radius:3px;border:1px solid #2d3348">/</kbd> Search<br>')
    parts.append('<kbd style="background:#1e2235;padding:2px 6px;border-radius:3px;border:1px solid #2d3348">Esc</kbd> Clear selection<br>')
    parts.append('Click node to highlight neighbors<br>')
    parts.append('Scroll to zoom, drag to pan')
    parts.append('</div>')

    return "\n".join(parts)


def _empty_report_html(domain: str) -> str:
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="generator" content="Raptor v0.1.0">
<title>Raptor Link Graph &mdash; {_esc(domain)}</title>
<style>
body {{
    background: #0f1117;
    color: #e2e8f0;
    font-family: 'SF Mono', monospace;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100vh;
    text-align: center;
}}
h1 {{ color: #22c55e; }}
p {{ color: #94a3b8; margin-top: 12px; }}
</style>
</head>
<body>
<div>
    <h1>&#129430; Raptor Link Graph</h1>
    <p>No pages found in crawl data for {_esc(domain)}.</p>
    <p style="color:#64748b">Run <code>raptor crawl</code> first to generate crawl JSON.</p>
</div>
</body>
</html>"""
