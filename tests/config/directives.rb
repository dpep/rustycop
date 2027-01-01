# Records what RuboCop makes of the directives in directives.yml:
#   bundle exec ruby tests/config/directives.rb > tests/config/directives.expected.yml
require 'rubocop'
require 'json'
require 'stringio'
require 'tmpdir'

NAME = 'Lint/RedundantCopDisableDirective'
Rainbow.enabled = false

def capture
  out, err = $stdout, $stderr
  $stdout, $stderr = StringIO.new, StringIO.new
  yield
  [$stdout.string, $stderr.string]
ensure
  $stdout, $stderr = out, err
end

def run_cli(source, config_path)
  out, err = capture do
    $stdin = StringIO.new(source)
    RuboCop::CLI.new.run(['--stdin', 'x.rb', '-f', 'json', '-c', config_path, '--cache', 'false',
                          '--display-suppressed'])
  ensure
    $stdin = STDIN
  end
  [JSON.parse(out)['files'][0]['offenses'], err]
end

def line_ranges(comment_config)
  comment_config.cop_disabled_line_ranges.filter_map do |cop, ranges|
    next if ranges.none? { |range| range.begin.to_f.finite? }

    [cop, *ranges.map { |r| "#{r.begin.to_f.finite? ? r.begin : 'config'}..#{r.end.to_f.finite? ? r.end : 'end'}" }].join(' ')
  end
end

def record(source, config)
  Dir.mktmpdir do |dir|
    path = File.join(dir, '.rubocop.yml')
    File.write(path, config)
    offenses, warnings = run_cli(source, path)
    store = RuboCop::ConfigStore.new
    store.options_config = path
    settings = store.for_pwd
    processed = RuboCop::ProcessedSource.new(source, 3.4, 'x.rb', parser_engine: :parser_prism)
    processed.config = settings
    processed.registry = RuboCop::Runner.new({}, store).send(:mobilized_cop_classes, settings)
    config = processed.comment_config
    bytes = ->(chars) { processed.buffer.source[0...chars].bytesize }
    {
      'comments' => processed.comments.map do |c|
        r = c.source_range
        own_line = processed.buffer.source_line(r.line)[0...r.column].strip.empty?
        "#{bytes.(r.begin_pos)} #{bytes.(r.end_pos)} #{r.line} #{own_line}"
      end,
      'ends' => (1..processed.lines.size).to_h { |l| [l, config.send(:statement_bounds_at, l).end] }
                                         .reject { |first, last| first == last },
      'ranges' => line_ranges(config),
      'opted_in' => config.opt_in_cops.to_a.sort,
      'warnings' => warnings.lines(chomp: true).grep(/\Ax\.rb/).uniq,
      'others' => offenses.reject { |o| o['cop_name'] == NAME }.map do |o|
        "#{o['cop_name']} #{o['location']['start_line']} #{o['location']['last_line']}#{' off' if o['suppressed']}"
      end.uniq,
      'redundant' => offenses.select { |o| o['cop_name'] == NAME }.map do |o|
        edits = o.dig('correction', 'edits')&.map do |e|
          [bytes.(e['begin_pos']), bytes.(e['end_pos']), e['replacement']]
        end
        at = o['location']
        ["#{at['start_line']}:#{at['start_column']}+#{at['length']}", o['message'], *edits&.flatten(1)]
      end
    }
  end
end

config = "AllCops:\n  TargetRubyVersion: 3.4\n  NewCops: pending\n  SuggestExtensions: false\n"
recorded = YAML.safe_load_file(File.join(__dir__, 'directives.yml')).to_h do |name, example|
  [name, record(example['source'], config + example['config'].to_s)]
end
puts '# Recorded by directives.rb', recorded.to_yaml(line_width: -1)
