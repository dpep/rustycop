# frozen_string_literal: true

require "zlib"

# Real files are mostly tidy, and specs show what their author thought of. This makes the other kind of input: real
# files with some lines changed at random, the same ones on every run.
module Mutate
  SEED = 20_260_517
  VARIANTS = 2
  # Those that leave a line as it is, or break the file, just have no effect.
  CHANGES = [
    ->(line) { line.sub(/\A {1,2}/, "") },
    ->(line) { "  #{line}" },
    ->(line) { " #{line}" },
    ->(line) { line.sub(/(?<=\S) (?=\S)/, "  ") },
    ->(line) { line.reverse.sub(/(?<=\S) (?=\S)/, "  ").reverse },
    ->(line) { line.sub(/ (?=[{}=+\-*\/|&<>?:])/, "") },
    ->(line) { line.sub(/(?<=[{}=+\-*\/|&<>,]) /, "") },
    ->(line) { line.sub(/(?=[,.()\[\]{}])/, " ") },
    ->(line) { line.sub(/(?<=[(\[{|!])/, " ") },
    ->(line) { line.sub(/(?<=[,(\[{|]) ?/, "\n") },
    ->(line) { line.sub(/(?=\.\w)/, "\n      ") },
    ->(line) { line.sub(/(?=[)\]}])/, "\n") },
    ->(line) { line.sub(/ (?=do\b|then\b|if\b|unless\b|\{|#)/, "\n") },
    ->(line) { line.sub(/(\w)\((.*)\)\z/, '\1 \2') },
    ->(line) { line.sub(/(\w) ([^=|&].*[\w"'\]])\z/, '\1(\2)') },
    ->(line) { line.sub(/=\s*(\S.*)\z/, '= (\1)') },
    ->(line) { line.tr("'", '"') },
    ->(line) { line.tr('"', "'") },
    ->(line) { line.sub(/\bif\b/, "unless") },
    ->(line) { line.sub(/&?\./, "&.") },
    ->(line) { line.sub(/,\z/, "") },
    ->(line) { line.sub(/(?<=\w|\))(?=\n?[)\]}])/, ",") },
    ->(line) { "#{line} # why" },
    ->(line) { "# why\n#{line}" },
    ->(line) { "#{line}\n" },
    ->(line) { "\n#{line}" },
    ->(line) { "#{line}\n#{line}" },
    ->(line) { "#{line};" },
    ->(line) { "#{line} if ready" },
    ->(line) { "begin\n#{line}\nend" },
    ->(line) { "#{line}\nx = y = nil" },
    ->(_) { "" }
  ].freeze

  module_function

  def variants(text, path)
    lines = text.split("\n", -1)
    return {} if lines.empty?

    Array.new(VARIANTS) { |i| "#{path} ~#{i}" }.to_h do |id|
      random = Random.new(Zlib.crc32("#{SEED} #{id}"))
      changed = lines.dup
      (1 + (lines.size / 25)).times do
        at = random.rand(lines.size)
        changed[at] = CHANGES.sample(random:).call(lines[at]) unless lines[at].strip.empty?
      end
      [id, changed.join("\n")]
    end
  end
end
