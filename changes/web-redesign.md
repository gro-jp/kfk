- **The web view speaks English, Japanese and Turkish.** Choose a language in the navigation menu (English, 日本語,
  Türkçe), or let it follow your browser. The choice is kept in a cookie, and live updates keep the language of
  their tab. Everything the view itself says is translated: pages, buttons, labels, errors, dates, relative times,
  numbers and what diwan notes on a node. What comes from your tasks (titles, specs, logs, transcripts) is shown as
  it is. The `kfk` commands stay in English.
- **A new design, light and dark.** A navigation rail with icons, state badges with an icon and a word (never colour
  alone), cards for the board and the overview, and a ticket drawer that opens beside the page. The overview shows
  where all work stands as one bar, and a slow pulse while agents are at work. Cards lift a little under the
  pointer, counts tick to their new value, and what changed in a live update is tinted for about two seconds. With
  reduced motion set in your system, nothing moves; the tint stays, without the fade.
- **Built and checked against WCAG 2.2 AA:** landmarks, headings, named controls and tables, a skip link, visible
  focus, targets of at least 24 px, contrast in both themes, the drawer as a dialog that keeps the keyboard inside
  it, and pages that work at 320 px wide. A screen reader hears only what matters from live updates: a new or
  answered question, and a ticket that is now stuck or done, at most once every ten seconds. The browser checks test
  all of this in the three languages and both themes; no person with a screen reader has tried it yet.
- Live updates can be paused for a tab (Pause updates); the pause is shown above the page title, with a button to
  resume.
- Transcript times are in your time zone, like the other times. A pause or resume that fails says why, and a ticket
  label that is not written as one is answered with how to write it. Under a paused ticket, a task that was taken
  but has not started says which ticket it waits for. Searching the grid treats I, İ, ı and i as one letter in every
  language, so English titles are found from the Turkish view too. A goal that asks you something is listed under
  Needs you, as its lane already counted it.
- The README shows the web view. Its pictures come from the demo data, and `tests/screenshots.sh` takes them again.
