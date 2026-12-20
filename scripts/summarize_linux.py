#!/usr/bin/env python3
"""Group comparable Linux desktop trials and emit a Markdown summary."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
from statistics import median


def reduce(rows):
    """Median of each recorded value, including per-process percentiles."""
    def value(path):
        values = []
        for row in rows:
            field = row
            for key in path.split("."):
                field = field[int(key)] if key.isdecimal() else field[key]
            values.append(field)
        return median(values)

    return value


def table(labels, rows):
    if not rows:
        return
    print("| " + " | ".join(labels) + " |")
    print("| --- |" + " ---: |" * (len(labels) - 1))
    for row in rows:
        print("| " + " | ".join(
            f"{v:.3f}".rstrip("0").rstrip(".").replace(".", ",") if isinstance(v, float) else str(v)
            for v in row) + " |")
    print()


def show(path):
    groups = defaultdict(list)
    seen = set()
    for line in path.read_text().splitlines():
        trial = json.loads(line)
        key = trial["case"], trial["cycle"]
        if key in seen:
            raise ValueError(f"Duplicate trial: {key}")
        seen.add(key)
        if trial.get("exact") is False or trial.get("undo") is False:
            raise ValueError(f"Incorrect contents: {key}")
        groups[trial["case"]].append(trial)

    print(f"## {path.name}\n")
    resources, pastes, timings, home, warm, planning = [], [], [], [], [], []
    saving, reviews, writing = [], [], []
    for case, trials in groups.items():
        value = reduce(trials)
        if case == "home":
            home.append([case, len(trials), value("first_art_ms"), value("home.rss"),
                         value("home.pss"), value("transitions.0.editor.rss"),
                         value("transitions.4.editor.rss"), value("transitions.4.home.rss"),
                         value("idle_percent_one_core") if "idle_percent_one_core" in trials[0] else "—"])
            continue
        if case.startswith("review-"):
            reviews.append([case, len(trials), value("words"), value("first_suggestion_ms"),
                            value("cpu_ms"), value("before.rss"), value("after.rss"),
                            value("after.peak")])
            continue
        resources.append([
            case, len(trials), value("first_text_ms"), value("settled.rss"), value("settled.pss"),
            value("idle_percent_one_core") if "idle_percent_one_core" in trials[0] else "—",
            value("idle_main_switches_s") if "idle_main_switches_s" in trials[0] else "—",
        ])
        if case == "writing":
            writing.append([case, len(trials), value("typing_percent_one_core"),
                            value("typing_rss"), value("typing_pss"), value("saved.rss"),
                            value("saved_while_typing"), value("final_save_ms")])
        elif case == "autosave":
            saving.append([case, value("typed"), value("maximum_gap_ms"),
                           value("saved_while_typing"), value("final_save_ms"),
                           value("typing_percent_one_core")])
        elif case.startswith("paste-warm-"):
            warm.append([case, value("warm.n"), value("cold.paste_ms"), value("warm.p50_ms"),
                         value("warm.p95_ms"), value("saved.p50_ms"), value("cold.after.rss"),
                         value("last.rss"), value("last.peak")])
        elif case.startswith("paste-"):
            pastes.append([case, value("paste_ms"), value("verified_ms"),
                           value("paste_peak") if "paste_peak" in trials[0] else "—",
                           value("extra_rss"), value("after.peak")])
        elif case.startswith(("outline-", "cards-")):
            planning.append([case, value("switch.n"), value("switch.p50_ms"), value("switch.p95_ms"),
                             value("plan_start.rss"), value("after_roundtrips.0.rss"),
                             value("after_roundtrips.1.rss"), value("logical_read_mib")])
        elif case.startswith("scenes-") or case in ("typing", "typing-5hz"):
            switches = "switch" in trials[0]
            name = "switch" if switches else "typing"
            timings.append([case, value(name + ".n"), value(name + ".p50_ms"),
                            value(name + ".p95_ms"),
                            value("after_roundtrips.0.rss") if switches else "—",
                            value("after_roundtrips.1.rss") if switches else "—",
                            value("typing_percent_one_core") if "typing_percent_one_core" in trials[0] else "—"])
    table(["Caso", "Procesos", "Palabras", "Sugerencia (ms)", "CPU (ms)", "RSS inicial (MiB)",
           "RSS sugerencia (MiB)", "Pico (MiB)"], reviews)
    table(["Caso", "Procesos", "Primer texto (ms)", "RSS (MiB)", "PSS (MiB)", "CPU en reposo (%)",
           "Cambios voluntarios del hilo principal/s"], resources)
    table(["Caso", "Procesos", "CPU al teclear (%)", "RSS al teclear (MiB)", "PSS al teclear (MiB)",
           "RSS tras guardar (MiB)", "Guardadas en curso", "Última tecla a verificación (ms)"], writing)
    table(["Caso", "Visible (ms)", "Verificado (ms)", "Δ pico antes de guardar (MiB)",
           "Δ RSS al guardar (MiB)", "Pico total (MiB)"], pastes)
    table(["Caso", "Repeticiones", "Primero (ms)", "p50 (ms)", "p95 (ms)",
           "Verificado p50 (ms)", "RSS inicial guardado (MiB)", "RSS tras deshacer (MiB)",
           "Pico (MiB)"], warm)
    table(["Caso", "Cambios", "p50 (ms)", "p95 (ms)", "RSS inicio (MiB)",
           "RSS vuelta 1 (MiB)", "RSS vuelta 2 (MiB)", "Lecturas lógicas (MiB)"], planning)
    table(["Caso", "Pulsaciones", "p50 (ms)", "p95 (ms)", "RSS vuelta 1 (MiB)", "RSS vuelta 2 (MiB)",
           "CPU al teclear (%)"], timings)
    table(["Caso", "Teclas", "Intervalo mayor (ms)", "Guardadas en curso",
           "Última tecla a verificación (ms)", "CPU al teclear (%)"], saving)
    table(["Caso", "Procesos", "Ilustración (ms)", "RSS (MiB)", "PSS (MiB)", "Editor 1 (MiB)",
           "Editor 5 (MiB)", "Inicio 5 (MiB)", "CPU en reposo (%)"], home)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, nargs="+")
    for source in parser.parse_args().files:
        show(source)
