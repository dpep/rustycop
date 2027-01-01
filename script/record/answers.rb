# frozen_string_literal: true

# usage: answers.rb DEFAULTS.json INPUTS.jsonl... > ANSWERS.jsonl
#        answers.rb --defaults > DEFAULTS.json
#
# What the RuboCop on the load path answers to inputs of any version's specs, under the defaults of
# the version that is in question: two versions of a cop compare only if both get the same options.

require_relative "replay"
require_relative "fixture"

core = RuboCop::ConfigLoader.default_configuration.keys.grep(%r{/})
if ARGV == ["--defaults"]
  puts JSON.pretty_generate(core.sort.to_h { |cop| [cop, Fixture.defaults(cop)] })
  exit
end

defaults, *inputs = ARGV
Fixture.defaults = JSON.parse(File.read(defaults))
$stderr = StringIO.new
seen = {}
inputs.each do |file|
  File.foreach(file) do |line|
    input = JSON.parse(line)
    cop = input["cop"]
    next if !core.include?(cop) || !Fixture.defaults(cop) || seen[input["id"]]

    seen[input["id"]] = true

    answer = begin
      Replay.call(Fixture.expand(input, cop))
    rescue StandardError => e
      "raises #{e.class}"
    end
    puts JSON.generate({ "cop" => cop, "id" => input["id"], "spec" => input["spec"], "answer" => answer })
  end
end
