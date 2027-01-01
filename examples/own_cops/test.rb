#!/usr/bin/env ruby
# frozen_string_literal: true

# Runs these cops in RuboCop and in rustycop, which have to agree. Needs a bundle with RuboCop.
#
# usage: cargo build --example own_cops && bundle exec examples/own_cops/test.rb target/debug/examples/own_cops

require 'json'
require 'open3'
require 'tmpdir'

PROGRAM = File.expand_path(ARGV.fetch(0))
HERE = __dir__
SOURCE = "x = 'é𝒳'; sleep 5\nsleep 2\nsleep 3 # rubocop:disable Acme/NoSleep\n# TODO: this\n# TODO: ACME-1\n"
FOUND = [['Acme/NoSleep', 1, 11], ['Acme/TodoNeedsTicket', 4, 3]].freeze
ONLY = %w[--only Acme].freeze

def test(name, files = { 'a.rb' => SOURCE })
  Dir.mktmpdir('own_cops') do |dir|
    config = File.read("#{HERE}/.rubocop.yml").gsub(/(?<=: )(?=\.\/cops|default)/, "#{HERE}/").gsub('/./', '/')
    files = { '.rubocop.yml' => "#{config}\nAllCops: {NewCops: disable, SuggestExtensions: false}\n", **files }
    files.each { |path, text| File.binwrite("#{dir}/#{path}", text) }
    # Counts how often the program starts.
    File.write("#{dir}/program", "#!/bin/sh\necho >> '#{dir}/starts'\nexec '#{PROGRAM}' \"$@\"\n")
    File.chmod(0o755, "#{dir}/program")
    yield File.realpath(dir)
  end
  puts "ok   #{name}"
rescue StandardError => e
  puts "FAIL #{name}: #{e.message} (#{e.backtrace_locations&.find { |at| at.label.start_with?('block') }&.lineno})"
  $failed = true
end

def equal(expected, actual)
  raise "expected #{expected.inspect}, not #{actual.inspect}" unless expected == actual
end

def run(dir, *command, stdin: '', **env)
  env = { 'RUSTYCOP_PROGRAM' => "#{dir}/program", 'RUBOCOP_CACHE_ROOT' => "#{dir}/cache",
          'RUSTYCOP_RUBOCOP' => 'bundle exec rubocop', **env.transform_keys(&:to_s) }
  out, err, status = Open3.capture3(env, *command, chdir: dir, stdin_data: stdin, binmode: true)
  [out.force_encoding('UTF-8'), err.force_encoding('UTF-8'), status.exitstatus]
end

def rubocop(dir, *args, **options) = run(dir, 'bundle', 'exec', 'rubocop', *args, **options)

def rustycop(dir, *args, **options) = run(dir, PROGRAM, *args, **options)

def files((out, err, _))
  JSON.parse(out)['files'].sort_by { |file| file['path'] }
rescue JSON::ParserError
  raise "no JSON: #{out}#{err}"
end

def found(result)
  files(result).flat_map { |file| file['offenses'] }
               .map { |found| [found['cop_name'], *found['location'].values_at('start_line', 'start_column')] }
end

def starts(dir) = File.exist?("#{dir}/starts") ? File.readlines("#{dir}/starts").size : 0

test('the same offenses and edits, whatever the line ends') do |dir|
  File.binwrite("#{dir}/bom.rb", "\xEF\xBB\xBF".b + SOURCE.b)
  File.binwrite("#{dir}/crlf.rb", SOURCE.gsub("\n", "\r\n"))
  theirs = rubocop(dir, *ONLY, '-f', 'json')
  # RuboCop counts the BOM as a column.
  equal([*FOUND, ['Acme/NoSleep', 1, 12], FOUND[1], *FOUND], found(theirs))
  equal(files(theirs), files(rustycop(dir, *ONLY, '-f', 'json', '--no-fallback')))
end

test('the program starts once per file, and once to check that it has the cops') do |dir|
  File.write("#{dir}/b.rb", SOURCE)
  rubocop(dir, *ONLY, '--cache', 'false')
  equal(3, starts(dir))
end

test('workers agree with one process') do |dir|
  8.times { |i| File.write("#{dir}/#{i}.rb", SOURCE) }
  equal(FOUND * 9, found(rubocop(dir, *ONLY, '--parallel', '-f', 'json')))
end

test('stdin counts, and not the file') do |dir|
  equal([['Acme/NoSleep', 2, 1]], found(rubocop(dir, *ONLY, '-f', 'json', '-s', 'a.rb', stdin: "x\nsleep 9\n")))
  equal([], found(rubocop(dir, *ONLY, '-f', 'json', '-s', 'a.rb', stdin: "x\n")))
end

test('options and config of the command') do |dir|
  File.write("#{dir}/other.yml", File.read("#{dir}/.rubocop.yml").sub('Max: 2', 'Max: 4'))
  File.write("#{dir}/.rubocop", "--display-style-guide --extra-details\n")
  File.write("#{dir}/a.rb", "sleep 4\nsleep 5\n")
  equal([['Acme/NoSleep', 2, 1]], found(rubocop(dir, *ONLY, '-f', 'json', '-c', 'other.yml')))
end

test('-a, in RuboCop and through rustycop') do |dir|
  fixed = SOURCE.sub('sleep 5', 'wait_for(5)')
  equal(1, rubocop(dir, *ONLY, '-a').last)
  equal(fixed, File.read("#{dir}/a.rb"))
  File.write("#{dir}/a.rb", SOURCE)
  out, err, status = rustycop(dir, *ONLY, '-a')
  raise err if status == 2

  equal([1, fixed], [status, File.read("#{dir}/a.rb")])
  raise out + err unless out.include?('1 offense corrected')
end

test('results are cached until the program changes') do |dir|
  rubocop(dir, *ONLY)
  equal(2, starts(dir))
  rubocop(dir, *ONLY)
  equal(3, starts(dir))
  File.write("#{dir}/program", "\n# Another build.\n", mode: 'a')
  rubocop(dir, *ONLY)
  equal(5, starts(dir))
end

test('no program, or one without the cops, is an error that says what to do') do |dir|
  _, err, status = rubocop(dir, *ONLY, RUSTYCOP_PROGRAM: 'dummy-program')
  equal([2, true], [status, err.include?('dummy-program isn\'t there. Build it')])

  File.write("#{dir}/.rubocop.yml", "require: ./new.rb\n")
  File.write("#{dir}/new.rb", <<~RUBY)
    require '#{File.expand_path('../../lib/rustycop/cop', HERE)}'
    module RuboCop::Cop::Acme
      class New < Rustycop::Cop; end
    end
  RUBY
  _, err, status = rubocop(dir, '--only', 'Acme/New')
  says = ['Unrecognized cop or department: Acme/New.', 'Is it built with these cops?']
  equal([2, says], [status, says.select { |text| err.include?(text) }])
  _, err, status = rubocop(dir, '--only', 'Acme/New', RUSTYCOP_PROGRAM: '')
  equal([2, true], [status, err.include?('Name it with `Rustycop::Cop.program = path`')])
end

# RuboCop takes a file alone if a directive names a cop that only it has.
HOUSE = <<~RUBY
  module RuboCop::Cop::House; end
  class RuboCop::Cop::House::Rule < RuboCop::Cop::Base
    def on_class(node) = add_offense(node)
  end
RUBY
WHOLE = "#{SOURCE}class A; end # rubocop:disable House/Rule\n".freeze

test('rustycop reports each offense once in files that RuboCop inspects alone', { 'a.rb' => WHOLE }) do |dir|
  File.write("#{dir}/house.rb", HOUSE)
  with_class = File.read("#{dir}/.rubocop.yml").sub(/^require: (.*)$/, 'require: [\1, ./house.rb]')
  # RuboCop refuses config that names a cop it lacks, so the plugin's defaults count.
  without = "require: ./house.rb\nAllCops: {NewCops: disable, SuggestExtensions: false}\n"
  { with_class => FOUND, without => [FOUND[0], ['Acme/NoSleep', 2, 1], FOUND[1]] }.each do |text, expected|
    File.write("#{dir}/.rubocop.yml", text)
    2.times do
      all = found(rustycop(dir, '-f', 'json', 'a.rb'))
      equal(expected, all.select { |cop, *| cop.match?(%r{^Acme/|^House/|Directive}) })
    end
  end
end

exit($failed ? 1 : 0)
