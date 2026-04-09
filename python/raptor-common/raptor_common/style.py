"""Raptor shared CLI styling built on Rich."""

from __future__ import annotations

import sys
from typing import IO, Any

from rich.console import Console
from rich.progress import (
    BarColumn,
    MofNCompleteColumn,
    Progress,
    SpinnerColumn,
    TextColumn,
    TimeElapsedColumn,
)
from rich.theme import Theme

RAPTOR_VERSION = "0.1.0"

# Raptor colour palette
_COLORS = {
    "raptor.primary": "#00b894",   # green
    "raptor.accent": "#55efc4",    # lime
    "raptor.info": "#00cec9",      # cyan
    "raptor.warning": "#fdcb6e",   # amber
    "raptor.error": "#e17055",     # coral
    "raptor.dim": "#636e72",       # gray
}

_THEME = Theme(
    {
        "raptor.primary": _COLORS["raptor.primary"],
        "raptor.accent": _COLORS["raptor.accent"],
        "raptor.info": _COLORS["raptor.info"],
        "raptor.warning": _COLORS["raptor.warning"],
        "raptor.error": _COLORS["raptor.error"],
        "raptor.dim": _COLORS["raptor.dim"],
    }
)

# Unicode characters as escape sequences for Windows cp1252 compatibility
_DINO = "\U0001f996"    # U+1F996 sauropod emoji
_CHECK = "\u2713"       # U+2713 check mark
_CROSS = "\u2717"       # U+2717 ballot x


class RaptorConsole:
    """Rich console wrapper with Raptor branding and convenience methods."""

    def __init__(
        self,
        file: IO[str] | None = None,
        force_terminal: bool = False,
        quiet: bool = False,
        no_color: bool = False,
    ) -> None:
        self.quiet = quiet
        self.console = Console(
            file=file or sys.stderr,
            force_terminal=force_terminal,
            theme=_THEME,
            no_color=no_color,
            highlight=False,
        )

    # ------------------------------------------------------------------
    # Public helpers
    # ------------------------------------------------------------------

    def header(
        self,
        subcommand: str,
        target: str,
        detail: str,
    ) -> None:
        """Print the Raptor banner line, target, and detail.

        Suppressed in quiet mode.
        """
        if self.quiet:
            return
        self.console.print(
            f"  [bold raptor.primary]Raptor v{RAPTOR_VERSION} -- {subcommand}  {_DINO}[/]"
        )
        self.console.print(f"  [raptor.info]{target}[/]")
        self.console.print(f"  [raptor.dim]{detail}[/]")

    def success(self, message: str) -> None:
        """Print a green success line. Suppressed in quiet mode."""
        if self.quiet:
            return
        self.console.print(f"  [raptor.primary]{_CHECK} {message}[/]")

    def error(self, message: str, hint: str | None = None) -> None:
        """Print a coral error line. Always shown even in quiet mode."""
        self.console.print(f"  [raptor.error]{_CROSS} {message}[/]")
        if hint:
            self.console.print(f"  [raptor.dim]{hint}[/]")

    def output(self, paths: dict[str, str]) -> None:
        """Print labelled output paths. Always shown even in quiet mode."""
        self.console.print("  [raptor.primary]Output:[/]")
        for label, path in paths.items():
            self.console.print(f"    [raptor.accent]{label}:[/] {path}")

    def next_steps(self, commands: list[str]) -> None:
        """Print suggested next commands. Suppressed in quiet mode."""
        if self.quiet:
            return
        self.console.print("  [raptor.dim]Next:[/]")
        for cmd in commands:
            self.console.print(f"    [raptor.info]{cmd}[/]")

    def info(self, message: str) -> None:
        """Print a dim informational message. Suppressed in quiet mode."""
        if self.quiet:
            return
        self.console.print(f"  [raptor.dim]{message}[/]")

    def progress(self, description: str) -> Progress:
        """Return a configured ``rich.progress.Progress`` context manager."""
        return Progress(
            SpinnerColumn(style="raptor.primary"),
            TextColumn("[raptor.primary]{task.description}"),
            BarColumn(
                complete_style="raptor.primary",
                finished_style="raptor.accent",
            ),
            MofNCompleteColumn(),
            TimeElapsedColumn(),
            console=self.console,
            transient=False,
        )

    def status(self, description: str) -> Any:
        """Return a ``console.status()`` spinner for indeterminate work."""
        return self.console.status(
            f"[raptor.primary]{description}[/]",
            spinner="dots",
            spinner_style="raptor.primary",
        )
