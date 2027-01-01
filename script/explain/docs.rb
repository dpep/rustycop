# Writes the comments of RuboCop's cops, which `--explain` prints:
#   bundle exec ruby script/explain/docs.rb > src/config/data/docs.txt
# A line `%% Cop/Name`, then the comment above its class without the `# `.
require 'rubocop'

abort "RuboCop #{RuboCop::Version::STRING}, not 1.93.0" unless RuboCop::Version::STRING == '1.93.0'

core = File.dirname(Object.const_source_location('RuboCop::Cop::Base').first)
cops = RuboCop::Cop::Registry.global.cops.select do |cop|
  Object.const_source_location(cop.name).first.start_with?(core)
end
cops.sort_by(&:cop_name).each do |cop|
  lines = RuboCop::Cop::CopDocumentation.new(cop).send(:comment_lines)
  abort "#{cop.cop_name}: a line starts with %%" if lines.any? { |line| line.start_with?('%%') }
  puts "%% #{cop.cop_name}", lines
end
