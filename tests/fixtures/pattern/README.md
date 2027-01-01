# Patterns

`recorded.json` holds NodePatterns from RuboCop 1.93.0 and seven of its plugin gems, those of
`script/pattern/odd.txt`, example code they match, and how often rubocop-ast 1.54.0 matched each and what it
captured. The patterns and most of the code are RuboCop's and the gems', under [their MIT licences](LICENSES.txt).

It is generated, and a small part of the whole comparison, which also covers patterns Ruby raises on and two
projects' code. To run that, in a bundle with RuboCop and the gems:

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
