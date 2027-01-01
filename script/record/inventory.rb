# frozen_string_literal: true

# The planning table: what each core cop costs to port.
module Inventory
  HEADER = %w[cop default examples with_offense ruby_lines fix safe_fix mixins forces].freeze

  module_function

  def write(path, cops, by_cop)
    rows = cops.map { |cop| row(cop, by_cop.fetch(cop, [])) }
    File.write(path, [HEADER, *rows].map { |row| row.join("\t") }.join("\n") + "\n")
  end

  def row(cop, examples)
    klass = RuboCop::Cop::Registry.global.find_by_cop_name(cop)
    config = RuboCop::ConfigLoader.default_configuration.for_cop(cop)
    fix = klass.support_autocorrect?
    safe = config.fetch("Safe", true) && config.fetch("SafeAutoCorrect", true)
    mixins = (klass.ancestors - RuboCop::Cop::Base.ancestors + klass.singleton_class.included_modules -
              RuboCop::Cop::Base.singleton_class.included_modules - [klass]).uniq
    [cop, { true => "on", false => "off" }.fetch(config["Enabled"], config["Enabled"]),
     examples.size, examples.count { |example| example["offenses"].any? },
     code_lines(klass), fix ? "yes" : "no", fix ? (safe ? "yes" : "no") : "-",
     names(mixins - [RuboCop::Cop::AutoCorrector]), names(Array(klass.joining_forces))]
  end

  def names(modules)
    list = modules.filter_map(&:name).map { |name| name.sub(/\ARuboCop::(Cop::)?/, "") }.sort
    list.empty? ? "-" : list.join(",")
  end

  def code_lines(klass)
    file = Object.const_source_location(klass.name).first
    File.foreach(file).count { |line| line.match?(/\S/) && !line.match?(/\A\s*#/) }
  end
end
