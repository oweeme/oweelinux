#!/usr/bin/env python3
"""Manuales de OweeLinux: todos los manuales del sistema en Markdown, con buscador. Uso: owee-help [manual]   (ej.: owee-help cajas)
Los manuales son archivos .md en /usr/share/owee/manuales (o desktop/manuales en el repositorio); se pueden añadir más sin tocar el programa."""
import os, re, sys
import gi
gi.require_version("Gtk", "4.0"); gi.require_version("Gdk", "4.0")
from gi.repository import Gtk, Gdk, Gio, GLib, Pango

HERE = os.path.dirname(os.path.abspath(__file__))
DIRS = ["/usr/share/owee/manuales", os.path.join(HERE, "..", "manuales")]
ACCENT = "#2A9D8F"

def manual_dir():
    return next((d for d in DIRS if os.path.isdir(d)), DIRS[0])

def title_of(text, fallback):
    m = re.search(r"^#\s+(.+)$", text, re.M)
    return m.group(1).strip() if m else fallback

def load_manuals():
    out = []
    d = manual_dir()
    try: names = sorted(f for f in os.listdir(d) if f.endswith(".md"))
    except OSError: names = []
    for f in names:
        try: text = open(os.path.join(d, f), encoding="utf-8").read()
        except OSError: continue
        key = re.sub(r"^\d+-", "", f[:-3])
        out.append({"key": key, "file": f, "title": title_of(text, key), "text": text})
    return out

INLINE = re.compile(r"(\*\*(.+?)\*\*)|(\*(.+?)\*)|(`([^`]+)`)|(\[([^\]]+)\]\(([^)]+)\))")

class View(Gtk.TextView):
    def __init__(self, on_link):
        super().__init__(editable=False, cursor_visible=False, wrap_mode=Gtk.WrapMode.WORD_CHAR, left_margin=28, right_margin=28, top_margin=20, bottom_margin=28, pixels_below_lines=3)
        self.on_link = on_link; self.links = {}
        b = self.get_buffer()
        mk = b.create_tag
        mk("h1", scale=1.7, weight=Pango.Weight.BOLD, pixels_above_lines=6, pixels_below_lines=10)
        mk("h2", scale=1.35, weight=Pango.Weight.BOLD, pixels_above_lines=16, pixels_below_lines=6)
        mk("h3", scale=1.15, weight=Pango.Weight.BOLD, pixels_above_lines=10, pixels_below_lines=4)
        mk("bold", weight=Pango.Weight.BOLD); mk("italic", style=Pango.Style.ITALIC)
        mk("code", family="monospace", background_rgba=self._rgba(0.5, 0.5, 0.5, 0.22))
        mk("block", family="monospace", background_rgba=self._rgba(0.5, 0.5, 0.5, 0.16), left_margin=44, right_margin=40, pixels_below_lines=0, wrap_mode=Gtk.WrapMode.CHAR)
        mk("quote", style=Pango.Style.ITALIC, left_margin=44, foreground_rgba=self._rgba(0.6, 0.6, 0.6, 1))
        mk("li", left_margin=46, indent=-16)
        mk("table", family="monospace", left_margin=34, pixels_below_lines=1)
        mk("hit", background="#E9C46A", foreground="#102019")
        g = Gtk.GestureClick(); g.connect("released", self.clicked); self.add_controller(g)
        m = Gtk.EventControllerMotion(); m.connect("motion", self.moved); self.add_controller(m)
    @staticmethod
    def _rgba(r, g, b, a):
        c = Gdk.RGBA(); c.red, c.green, c.blue, c.alpha = r, g, b, a; return c
    def link_at(self, x, y):
        ok, it = self.get_iter_at_location(*self.window_to_buffer_coords(Gtk.TextWindowType.WIDGET, int(x), int(y)))
        if not ok: return None
        for t in it.get_tags():
            if t.get_property("name") in self.links: return self.links[t.get_property("name")]
        return None
    def clicked(self, g, n, x, y):
        if self.get_buffer().get_has_selection(): return
        u = self.link_at(x, y)
        if u: self.on_link(u)
    def moved(self, c, x, y):
        self.set_cursor_from_name("pointer" if self.link_at(x, y) else "text")
    def inline(self, text, base=()):
        b = self.get_buffer(); pos = 0
        for m in INLINE.finditer(text):
            if m.start() > pos: b.insert_with_tags_by_name(b.get_end_iter(), text[pos:m.start()], *base)
            if m.group(2): b.insert_with_tags_by_name(b.get_end_iter(), m.group(2), "bold", *base)
            elif m.group(4): b.insert_with_tags_by_name(b.get_end_iter(), m.group(4), "italic", *base)
            elif m.group(6): b.insert_with_tags_by_name(b.get_end_iter(), m.group(6), "code", *base)
            else:
                name = "link%d" % len(self.links); self.links[name] = m.group(9)
                t = b.create_tag(name, foreground=ACCENT, underline=Pango.Underline.SINGLE)
                b.insert_with_tags(b.get_end_iter(), m.group(8), t)
            pos = m.end()
        if pos < len(text): b.insert_with_tags_by_name(b.get_end_iter(), text[pos:], *base)
    def render(self, md, query=""):
        b = self.get_buffer(); b.set_text(""); self.links = {}
        for t in [t for t in self._link_tags()]: b.get_tag_table().remove(t)
        lines = md.splitlines(); i = 0; code = False
        def nl(): b.insert(b.get_end_iter(), "\n")
        while i < len(lines):
            l = lines[i]; i += 1
            if l.strip().startswith("```"):
                code = not code
                if not code: nl()
                continue
            if code:
                b.insert_with_tags_by_name(b.get_end_iter(), l + "\n", "block"); continue
            s = l.strip()
            if not s:
                if not self._ends_blank(): nl()
                continue
            h = re.match(r"^(#{1,3})\s+(.*)$", s)
            if h:
                self.inline(h.group(2), ("h%d" % len(h.group(1)),)); nl(); continue
            if re.match(r"^[-*_]{3,}$", s): b.insert(b.get_end_iter(), "─" * 40 + "\n"); continue
            if s.startswith("|"):
                if re.match(r"^\|[\s:|-]+\|?$", s): continue
                cells = [c.strip() for c in s.strip("|").split("|")]
                b.insert_with_tags_by_name(b.get_end_iter(), "  ".join(cells) + "\n", "table"); continue
            if s.startswith(">"):
                self.inline(s.lstrip("> "), ("quote",)); nl(); continue
            li = re.match(r"^(\s*)([-*]|\d+\.)\s+(.*)$", l)
            if li:
                bullet = "•" if li.group(2) in "-*" else li.group(2)
                b.insert_with_tags_by_name(b.get_end_iter(), ("    " * (len(li.group(1)) // 2)) + bullet + " ", "li"); self.inline(li.group(3), ("li",)); nl(); continue
            self.inline(s); nl()
        if query: self.highlight(query)
    def _link_tags(self):
        tags = []; self.get_buffer().get_tag_table().foreach(lambda t: tags.append(t) if (t.get_property("name") or "").startswith("link") else None)
        return tags
    def _ends_blank(self):
        b = self.get_buffer(); e = b.get_end_iter(); s = e.copy()
        if not s.backward_chars(2): return True
        return s.get_text(e) == "\n\n"
    def highlight(self, q):
        b = self.get_buffer(); start = b.get_start_iter(); first = None
        while True:
            f = start.forward_search(q, Gtk.TextSearchFlags.CASE_INSENSITIVE, None)
            if not f: break
            a, z = f; b.apply_tag_by_name("hit", a, z); first = first or a; start = z
        if first: GLib.idle_add(lambda: (self.scroll_to_iter(first, 0.1, True, 0, 0.1), False)[1])

class App(Gtk.Application):
    def __init__(self, want):
        super().__init__(application_id="org.oweelinux.Help"); self.want = want; self.manuals = load_manuals(); self.current = None
    def do_activate(self):
        w = self.get_active_window()
        if w: w.present(); return
        w = Gtk.ApplicationWindow(application=self, title="Manuales de OweeLinux", default_width=1000, default_height=680)
        paned = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, position=270, shrink_start_child=False, resize_start_child=False)
        side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin_top=10, margin_bottom=10, margin_start=10, margin_end=6)
        self.search = Gtk.SearchEntry(placeholder_text="Buscar en los manuales…"); self.search.connect("search-changed", self.on_search)
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE); self.list.connect("row-selected", self.on_row)
        side.append(self.search); side.append(Gtk.ScrolledWindow(child=self.list, vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER))
        self.view = View(self.open_link)
        paned.set_start_child(side); paned.set_end_child(Gtk.ScrolledWindow(child=self.view, hexpand=True, vexpand=True))
        w.set_child(paned)
        key = Gtk.EventControllerKey(); key.connect("key-pressed", lambda c, k, kc, st: (self.search.grab_focus(), True)[1] if (k == Gdk.KEY_f and st & Gdk.ModifierType.CONTROL_MASK) else (w.close(), True)[1] if k == Gdk.KEY_Escape and not self.search.get_text() else False)
        w.add_controller(key)
        if not self.manuals:
            self.view.get_buffer().set_text("No se encontraron manuales en %s." % manual_dir())
        self.fill(); self.pick(self.want); w.present()
    def fill(self, query=""):
        while (r := self.list.get_row_at_index(0)): self.list.remove(r)
        self.shown = []
        for m in self.manuals:
            if query and query.lower() not in (m["title"] + " " + m["text"]).lower(): continue
            n = m["text"].lower().count(query.lower()) if query else 0
            row = Gtk.ListBoxRow(child=Gtk.Label(label=m["title"] + (f"  ({n})" if query else ""), xalign=0, margin_top=7, margin_bottom=7, margin_start=8, wrap=True))
            self.list.append(row); self.shown.append(m)
    def pick(self, key):
        for i, m in enumerate(self.shown):
            if key and (m["key"] == key or key in m["key"] or key.lower() in m["title"].lower()): self.list.select_row(self.list.get_row_at_index(i)); return
        if self.shown: self.list.select_row(self.list.get_row_at_index(0))
    def on_search(self, e):
        q = e.get_text().strip(); cur = self.current; self.fill(q)
        if self.shown: self.pick(cur["key"] if cur and any(m is cur for m in self.shown) else None)
        elif q: self.view.get_buffer().set_text("Ningún manual menciona «%s»." % q)
    def on_row(self, lb, row):
        if not row or row.get_index() >= len(self.shown): return
        self.current = self.shown[row.get_index()]; self.view.render(self.current["text"], self.search.get_text().strip())
    def open_link(self, url):
        if re.match(r"^https?://", url): Gio.AppInfo.launch_default_for_uri(url, None); return
        key = re.sub(r"^\d+-", "", os.path.basename(url).replace(".md", "").replace("manual:", ""))
        self.search.set_text(""); self.fill(); self.pick(key)

if __name__ == "__main__":
    sys.exit(App(sys.argv[1] if len(sys.argv) > 1 else "").run([sys.argv[0]]))
