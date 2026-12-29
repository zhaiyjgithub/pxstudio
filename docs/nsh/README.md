# NSH documentation snapshot

A local copy of the Native Shell docs from https://nsh.dev, taken on 2026-12-28 for NSH 0.11
(the version the crates pin, `nsh-core = "0.11.1"`). Every page listed in `llms.txt` was downloaded as Markdown
(`<url>.md`), keeping the site's paths: `docs/` (guides), `elements/`, `modules/`, and
`zh-CN/` (Chinese translations). `llms-full.txt` is every page in one file.

Use this copy instead of WebFetch (blocked for nsh.dev) and instead of the `nsh-preview` MCP docs
tool (which only serves NSH 0.8). Refresh it when the pinned NSH version changes:

```sh
cd docs/nsh
curl -sSf -o llms.txt https://nsh.dev/llms.txt
curl -sSf -o llms-full.txt https://nsh.dev/llms-full.txt
grep -oE 'https://nsh\.dev/[^ )]+\.md' llms.txt | sort -u | while read -r u; do
  p="${u#https://nsh.dev/}"; mkdir -p "$(dirname "$p")"; curl -sSf -o "$p" "$u"
done
```
