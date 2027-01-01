# Records what RuboCop prints for cases.yml:
#   bundle exec ruby tests/cli/record.rb > tests/cli/expected.yml
# Each run gets its own process, as RuboCop keeps state. The format is matched
# by src/cli/tests.rs.
require 'yaml'
require 'json'
require 'open3'
require 'shellwords'
require 'tmpdir'
require 'fileutils'

CASES = YAML.safe_load_file(File.join(__dir__, 'cases.yml'))['projects']

def run_rubocop(offenses, args)
  require 'rubocop'
  RuboCop::Runner.prepend(Module.new do
    define_method(:inspect_file) do |source, team = nil|
      next [[], false] if team&.cops&.map(&:name) == ['Lint/RedundantCopDisableDirective']

      path = source.buffer.name.delete_prefix("#{Dir.pwd}/")
      listed = offenses.fetch(path, []).select { |o| !@options[:only] || names?(@options[:only], o) }
      [listed.map { |offense| build(source, offense) }, false]
    end

    def names?(only, offense)
      only.any? { |name| offense['cop'] == name || offense['cop'].start_with?("#{name}/") }
    end

    def build(source, offense)
      cop, at = offense.values_at('cop', 'at')
      range = ->(from, to) { Parser::Source::Range.new(source.buffer, from, to) }
      config = @config_store.for_file(source.buffer.name)
      message = RuboCop::Cop::MessageAnnotator
                .new(config, cop, config.for_badge(RuboCop::Cop::Badge.parse(cop)), @options)
                .annotate(offense['message'])
      status = offense['fix'] ? :uncorrected : :unsupported
      status = :disabled if offense['suppressed']
      known = RuboCop::Cop::Offense.instance_method(:initialize).parameters.map(&:last)
      more = { justification: offense['reason'], correction_safe: !offense['unsafe'] }
      if known.include?(:corrections)
        more[:corrections] = (offense['fix'] || []).map { |e| RuboCop::Cop::Offense::Correction.new(*e) }
      end
      RuboCop::Cop::Offense.new(
        offense['severity'], at.empty? ? RuboCop::Cop::Offense::NO_LOCATION : range.(*at), message, cop,
        status, **more.slice(*known)
      )
    end
  end)
  exit RuboCop::CLI.new.run(['--cache', 'false', *args])
end

if ARGV.first == 'run'
  # The project's lockfile, not that of the bundle RuboCop itself runs in.
  Bundler.define_singleton_method(:default_lockfile) do
    File.exist?('Gemfile.lock') ? Pathname('Gemfile.lock') : raise(Bundler::GemfileNotFound)
  end
  run_rubocop(CASES[ARGV[1]]['offenses'], Shellwords.split(ARGV[2]))
end

def record(name, args, root, stdin)
  env = { 'CI' => nil, 'RUBOCOP_OPTS' => nil, 'TERM' => 'xterm' }
  out, err, status = Open3.capture3(env, 'bundle', 'exec', 'ruby', File.expand_path(__FILE__), 'run', name, args,
                                    chdir: root, stdin_data: stdin)
  clean = ->(text) { text.gsub(root, '@') }
  out = out.sub(/,"ruby_engine":.*?"ruby_platform":".*?"/, '').sub(/^Finished in .*/, 'Finished in N seconds')
  { 'args' => args, 'status' => status.exitstatus, 'out' => clean.(out), 'err' => clean.(err).gsub(%r{^/.*:in '.*\n}, '') }
end

recorded = CASES.transform_values.with_index do |project, i|
  Dir.mktmpdir(nil, '/tmp') do |dir|
    root = File.realpath(dir)
    project['files'].merge('.rubocop.yml' => project['config']).each do |path, text|
      FileUtils.mkdir_p(File.dirname(File.join(root, path)))
      File.write(File.join(root, path), text)
    end
    project['files'].keys.each_with_index { |path, n| File.utime(n, n, File.join(root, path)) }
    project['runs'].map { |args| record(CASES.keys[i], args, root, project['files']['lib/many.rb'].to_s) }
  end
end
puts '# Recorded by record.rb', recorded.to_yaml(line_width: -1)
