# frozen_string_literal: true

# The files that some cops load, apart from RuboCop's own cops, which
# `cargo run --example ruby_cops` takes after a `--`:
#
#     ruby script/rubycop/loaded.rb COP.rb...
#
# `ruby -r` loads the gem that has the cops.

require "rubocop"

cops = ARGV.map { |path| File.realpath(path) }
before = $LOADED_FEATURES.dup
cops.each { |path| require path }
root = File.dirname(Object.const_source_location("RuboCop::Cop::Util").first)
ours, others = $LOADED_FEATURES.partition { |path| path.start_with?(File.expand_path("../..", root)) }
plugins = others.grep(/rubocop/)
puts (ours.grep(%r{/cop/(mixin/|util\.rb)}) + (plugins | (others - before))).grep(/\.rb\z/) - cops
