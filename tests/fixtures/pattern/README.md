# Patterns

`recorded.json` holds NodePatterns, code to match them with, and what rubocop-ast 1.54.0 made of each: how often it
matched, and what it captured. The patterns come from RuboCop 1.93.0, from seven of its plugin gems, and from
`script/pattern/odd.txt`, which has unusual ones of our own. Theirs and most of the code are under [their MIT
licences](LICENSES.txt).

It is generated, and a small part of the whole comparison, which also covers patterns that Ruby raises on and the code
of two projects. To run that, in a bundle with RuboCop and the gems:

```sh
bundle exec ruby script/pattern/collect.rb GEM... > patterns.json
script/pattern/sources.py GEM_DIRECTORY... -- PROJECT:COUNT... > sources.jsonl
bundle exec ruby script/pattern/match.rb patterns.json sources.jsonl 0 1 > theirs
cargo run --release --example pattern_match -- patterns.json sources.jsonl > ours
script/pattern/compare.py patterns.json ours theirs
script/pattern/record.py patterns.json sources.jsonl theirs
```

Functions and parameters that cops supply are replaced on both sides by one that answers from a hash of what it
is given, so that what is compared is the matcher.
