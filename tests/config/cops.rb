# Records RuboCop's own cops, in registry order: name, whether it corrects, first and last Ruby it supports.
# bundle exec ruby tests/config/cops.rb > src/config/data/cops.tsv
require 'rubocop'
require 'cop_gem' if ENV['RECORD_GEM'] # See script/versions.py.
registry = RuboCop::Cop::Registry.global
names = ENV['RECORD_GEM'] ? CopGem.cops : registry.names
names.each do |name|
  cop = registry.find_by_cop_name(name)
  versions = [(cop.required_minimum_ruby_version if cop.respond_to?(:required_minimum_ruby_version)),
              (cop.required_maximum_ruby_version if cop.respond_to?(:required_maximum_ruby_version))]
  puts [name, cop.support_autocorrect? ? 1 : 0, *versions].join("\t")
end
