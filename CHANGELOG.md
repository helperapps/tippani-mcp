# Changelog

Each version's section is its GitHub release's notes (release.yml), and what `check_for_update` shows.

## 0.1.5

- Starts only for Tippani: it checks the extension's id itself, as well as the browser doing so. Tippani is now in
  the Chrome Web Store; run the install line again to update.

## 0.1.4

- Ready for Tippani's Chrome Web Store and Microsoft Edge Add-ons versions, once they are out. Already have
  tippani-mcp? Run the install line again, so your browser lets the store version start it.

## 0.1.3

- **Fixed:** `get_item` always answered "bad request" (its `id` was dropped on the way to Tippani).
- **New tools:** `list_mentions` (notes and comments that tag you, unread ones marked), `recent_activity` (new items and
  comments, optionally since a time), `export_page` (a page's highlights, notes and comments as Markdown, to save or
  turn into a PDF) and `check_for_update`.
- `search` takes `author`: items someone made or commented on.
- Items say who made them; tags read "@Name"; `mentionsYou` and `unread` mark what is for you.
- Bad arguments say what to fix; an older Tippani extension says to update itself.
- Tells you when a newer tippani-mcp is out (once per session; `TIPPANI_MCP_NO_UPDATE_CHECK=1` turns it off).
- Needs a Tippani extension from 2026-12-13 or later for the new tools and `get_item`.

## 0.1.2

- The install script prints how to add tippani-mcp to any MCP app, not only Claude.
