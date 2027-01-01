# Records which characters and texts some patterns match:
#   ruby tests/config/regexp.rb > tests/config/regexp.tsv
# Each line has a pattern, the code points it matches, in hexadecimal, and the
# places in TEXTS that it finds. The characters are in every Unicode version.
CHARACTERS = [*0..0x300, 0x661, 0x1680, 0x2028, 0x203f, 0x3000, 0x3042, 0xff10, 0xff44].freeze
TEXTS = ["xé", "é x", "é\b", "b é", "x", "日本 1"].freeze
CLASSES = %w[alnum alpha blank digit lower punct space upper word].freeze
PATTERNS = [
  *CLASSES.flat_map { |name| ["[[:#{name}:]]", "[[:^#{name}:]]", "[^[:#{name}:]]", "[[:#{name}:]-]"] },
  '\p{Word}', '\P{Word}', '\p{^Word}', '\p{word}', '\p{Digit}', '\P{Digit}', '\p{Space}', '\P{Space}', '\p{Alpha}',
  '\w', '\W', '\s', '\S', '\d', '\D', '\h', '[\w-]', '[^\w]', '(?i)\w', '(?i)[[:word:]]',
  '\b', '\B', 'x\b', '\bé', 'x\Bé', '[\b]', '\\\\b', '\b\w+\b', '(?<!\w)x', '\b本\b', '[[:space:]]+1\b'
].freeze

ranges = lambda do |found|
  found.slice_when { |a, b| b != a + 1 }.map { |run| [run.first, run.last].uniq.map { |n| n.to_s(16) }.join("-") }
end
PATTERNS.each do |pattern|
  regexp = Regexp.new(pattern)
  found = CHARACTERS.select { |code| regexp.match?([code].pack("U")) }
  places = TEXTS.map { |text| text.byteindex(regexp) || "-" }
  puts [pattern, ranges.(found).join(" "), places.join(" ")].join("\t")
end
