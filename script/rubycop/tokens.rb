# frozen_string_literal: true

# What RuboCop knows of files' tokens and of the comments that belong to nodes, for
# the interpreter of Ruby cops to be compared with:
#
#   bundle exec ruby script/rubycop/tokens.rb tests/rubycop/tokens/*.rb > tests/rubycop/tokens.txt
#
# RUBY is the version to read them as. Each file's lines: `token TYPE START-END TEXT` in
# the order of `tokens`, with what `space_before?` and `space_after?` say as `<` and `>`;
# `sorted` with their places in `sorted_tokens`, `within` with those of the first and last
# token in a node, and `comments` with a node's. A node is its type and range.

require "rubocop"

version = ENV.fetch("RUBY", "3.4").to_f
ARGV.each do |path|
  source = RuboCop::ProcessedSource.from_file(path, version)
  puts "file #{path}"
  next unless source.ast

  tokens = source.tokens
  places = {}.compare_by_identity
  tokens.each_with_index { |token, place| places[token] = place }
  tokens.each do |token|
    spaces = "#{"<" if token.space_before?}#{">" if token.space_after?}"
    puts "token #{token.type} #{token.begin_pos}-#{token.end_pos} #{spaces} #{token.text.dump}"
  end
  puts "sorted #{source.sorted_tokens.map { |token| places[token] }.join(" ")}"
  comments = source.ast_with_comments
  source.ast.each_node do |node|
    # The `Encoding` in an `__ENCODING__` has no place at all.
    range = (node.source_range if node.loc) or next
    name = "#{node.type}[#{range.begin_pos}-#{range.end_pos}]"
    within = source.tokens_within(node).to_a
    puts "within #{name} #{places[within.first]} #{places[within.last]}"
    own = comments[node]
    puts "comments #{name} #{own.map { |comment| comment.source_range.begin_pos }.join(" ")}" if own.any?
  end
end
