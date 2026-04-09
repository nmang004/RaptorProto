"""Named Entity Recognition pipeline for crawl page content."""

from __future__ import annotations

from typing import Any

import spacy
from spacy.language import Language


# Entity categories relevant to SEO analysis
ENTITY_CATEGORIES = [
    "GPE",        # Geopolitical entities (cities, states, countries)
    "ORG",        # Organizations
    "PERSON",     # People
    "DATE",       # Dates
    "MONEY",      # Monetary values
    "QUANTITY",   # Quantities
    "PRODUCT",    # Products
    "FAC",        # Facilities/landmarks
    "NORP",       # Nationalities/groups
    "PEST",       # Custom: pest types
    "TREATMENT",  # Custom: pest control treatments
]

# Custom pest control entity patterns
PEST_PATTERNS = [
    {"label": "PEST", "pattern": pattern}
    for pattern in [
        "mosquitoes", "mosquito", "termites", "termite",
        "cockroaches", "cockroach", "roaches", "roach",
        "bed bugs", "bed bug",
        "rodents", "rodent", "mice", "mouse", "rats", "rat",
        "ants", "ant", "fire ants",
        "spiders", "spider", "brown recluse", "black widow",
        "wasps", "wasp", "hornets", "yellow jackets",
        "ticks", "tick", "fleas", "flea",
        "wildlife", "raccoons", "raccoon", "squirrels", "squirrel",
        "bats", "bat", "opossums", "opossum",
        "silverfish", "earwigs", "centipedes", "millipedes",
    ]
]

TREATMENT_PATTERNS = [
    {"label": "TREATMENT", "pattern": pattern}
    for pattern in [
        "baiting", "bait stations", "fumigation", "heat treatment",
        "exclusion", "IPM", "integrated pest management",
        "pesticide", "insecticide", "repellent", "herbicide",
        "trapping", "extermination", "pest control",
        "liquid treatment", "foam treatment", "dust treatment",
        "perimeter spray", "yard spray", "fogging",
    ]
]


def load_model(model_name: str) -> Language:
    """Load spaCy model and add custom pest-control entity patterns.

    Args:
        model_name: spaCy model identifier (e.g., 'en_core_web_sm').

    Returns:
        Loaded spaCy Language pipeline with EntityRuler added.
    """
    try:
        nlp = spacy.load(model_name)
    except OSError:
        print(f"Error: spaCy model '{model_name}' not found.")
        print(f"  Install with: python -m spacy download {model_name}")
        raise SystemExit(1)

    # Add EntityRuler before NER for custom patterns
    ruler = nlp.add_pipe("entity_ruler", before="ner")
    ruler.add_patterns(PEST_PATTERNS + TREATMENT_PATTERNS)

    return nlp


def process_pages(
    nlp: Language,
    pages: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Run NER on each page's body text.

    Args:
        nlp: Loaded spaCy model with custom patterns.
        pages: List of page dicts from crawl JSON (must have body_text).

    Returns:
        List of entity result dicts, one per page that had body text.
    """
    results = []

    for page in pages:
        url = page["url"]
        body_text = page.get("body_text", "")
        word_count = page.get("word_count", 0)

        if not body_text.strip():
            continue

        # Cap text length to avoid OOM on huge pages
        doc = nlp(body_text[:100_000])

        # Count entities by category
        entity_counts: dict[str, int] = {}
        entity_list: list[dict[str, str]] = []

        for ent in doc.ents:
            label = ent.label_
            entity_counts[label] = entity_counts.get(label, 0) + 1
            entity_list.append({"text": ent.text, "label": label})

        # Deduplicated entity set (unique text+label pairs)
        unique_entities: dict[str, set[str]] = {}
        for ent in entity_list:
            key = ent["label"]
            unique_entities.setdefault(key, set()).add(ent["text"].lower())

        results.append({
            "url": url,
            "title": page.get("title", ""),
            "word_count": word_count,
            "depth": page.get("depth", 0),
            "entity_counts": entity_counts,
            "entities": entity_list,
            "unique_entities": {k: sorted(v) for k, v in unique_entities.items()},
            "total_entities": len(entity_list),
            "unique_entity_count": sum(len(v) for v in unique_entities.values()),
        })

    return results
