# Records DidYouMean's suggestions: bundle exec ruby tests/config/similar.rb > tests/config/similar.tsv
require 'rubocop'
names = RuboCop::Cop::Registry.global.names
%w[Style/Linelength Style/StringLiteral Style/Foo Lint/Dbugger Metrics/MethodLenght Layout/Foo X Styl Naming/Filename
   Lint/UselessAssigment Style/FrozenString Layout/SpaceAround Security/Evl abc Rails/Output].each do |name|
  puts "#{name}\t#{RuboCop::NameSimilarity.find_similar_names(name, names).join(', ')}"
end
