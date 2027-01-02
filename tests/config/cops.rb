# Records RuboCop's own cops, in registry order: name, whether it corrects, first and last Ruby it supports.
# bundle exec ruby tests/config/cops.rb > src/config/data/cops.tsv
#
# script/record_gem.sh records those of a gem, in src/gems/GEM.tsv. They also have the gems that a project must
# have locked for them, and the cops that don't correct in the same round, as the gem says with only RuboCop beside it.
require 'rubocop'

def apart(registry)
  pairs = registry.names.flat_map do |name|
    registry.find_by_cop_name(name).autocorrect_incompatible_with.map { |other| [name, other.cop_name].sort }
  end
  pairs.uniq
end

registry = RuboCop::Cop::Registry.global
gem = ENV.fetch('RECORD_GEM', nil)
if gem
  known = apart(registry)
  require 'cop_gem'
  cops = CopGem.cops
  apart = apart(registry) - known
  # One table serves projects with the gem and without it.
  between = apart.reject { |pair| pair.intersect?(cops) }
  abort "#{gem} keeps RuboCop's own cops apart: #{between}" if between.any?
end

(cops || registry.names).each do |name|
  cop = registry.find_by_cop_name(name)
  versions = [(cop.required_minimum_ruby_version if cop.respond_to?(:required_minimum_ruby_version)),
              (cop.required_maximum_ruby_version if cop.respond_to?(:required_maximum_ruby_version))]
  if gem
    needs = cop.gem_requirements.map { |locked, versions| "#{locked} #{versions}" }.join(', ')
    others = apart.select { |pair| pair.include?(name) }.map { |pair| (pair - [name]).first }.sort
    versions.push(needs, others.join(' '))
  end
  puts [name, cop.support_autocorrect? ? 1 : 0, *versions].join("\t")
end
