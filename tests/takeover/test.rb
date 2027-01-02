#!/usr/bin/env ruby
# frozen_string_literal: true

# Runs `rubocop` with and without lib/rustycop/takeover.rb, which has to make no difference. Needs a bundle with
# RuboCop 1.93.0. What needs other RuboCops, installed without a bundle, is skipped if they are missing.
#
# usage: cargo build && bundle exec tests/takeover/test.rb target/debug/rustycop [GEMFILE ...]
#
# Each GEMFILE is of a bundle with another RuboCop from 1.88.0 on, in the same BUNDLE_PATH unless it has its own.

require "json"
require "open3"
require "shellwords"
require "tmpdir"

PROGRAM = File.expand_path(ARGV.fetch(0))
LIB = File.expand_path("../../lib", __dir__)
CONFIG = "AllCops: {NewCops: disable, SuggestExtensions: false}\n"
HERE = { ".rubocop" => "-r rustycop/takeover\n", ".rubocop.yml" => CONFIG, "a.rb" => "x = [ 1 ]\n", "ok.rb" => "" }.freeze

def test(name, files = {})
  Dir.mktmpdir("takeover") do |dir|
    HERE.merge(files).each { |path, text| text && File.write("#{dir}/#{path}", text) }
    # Counts how often the program starts.
    File.write("#{dir}/program", "#!/bin/sh\necho >> #{"#{dir}/starts".shellescape}\nexec #{PROGRAM.shellescape} \"$@\"\n")
    File.chmod(0o755, "#{dir}/program")
    result = yield File.realpath(dir)
    puts "#{result == :skip ? "skip" : "ok  "} #{name}"
  end
rescue StandardError => e
  puts "FAIL #{name}: #{e.message} (#{e.backtrace_locations&.find { |at| at.label.start_with?("block") }&.lineno})"
  $failed = true
end

def equal(expected, actual)
  raise "expected #{expected.inspect}, not #{actual.inspect}" unless expected == actual
end

def run(dir, *command, stdin: "", chdir: dir, bundle: true, **env)
  env = { "RUSTYCOP_PROGRAM" => "#{dir}/program", "RUBOCOP_CACHE_ROOT" => "#{dir}/cache", "RUBYLIB" => LIB,
          **env.transform_keys(&:to_s) }
  return Bundler.with_unbundled_env { run(dir, *command, stdin: stdin, chdir: chdir, **env) } unless bundle

  out, err, status = Open3.capture3(env, *command, chdir: chdir, stdin_data: stdin, binmode: true)
  [out.force_encoding("UTF-8"), err.force_encoding("UTF-8"), status.exitstatus]
end

def rubocop(dir, *args, **options) = run(dir, "bundle", "exec", "rubocop", *args, **options)

def starts(dir) = File.exist?("#{dir}/starts") ? File.readlines("#{dir}/starts").size : 0

# Output, stderr and exit code are those of RuboCop, and the program has run `times` times. With `error`, ours may
# be in other words.
def same(dir, *args, times: 1, error: false, **options)
  theirs = rubocop(dir, *args, RUSTYCOP_TAKEOVER: "off", RUBOCOP_CACHE_ROOT: "#{dir}/theirs", **options)
  equal(0, starts(dir))
  ours = rubocop(dir, *args, **options)
  ours[1] = theirs[1] if error && !ours[1].empty? && !theirs[1].empty?
  raise "#{args}: expected #{theirs}, not #{ours}" unless theirs == ours

  equal([args, times], [args, starts(dir)])
  File.delete("#{dir}/starts") if times.positive?
  ours
end

test("options, formats and exit codes", "with space.rb" => "y = 1\n") do |dir|
  same(dir)
  same(dir, "ok.rb", "--only", "Style/StringLiterals")
  same(dir, "with space.rb", "-f", "simple")
  same(dir, "-f", "emacs", "--parallel")
  same(dir, "--cache", "false", "--color")
  same(dir, "missing.rb", error: true)
  same(dir, "--nope", error: true)
  same(dir, "-c", "missing.yml", error: true)
  same(dir, "-L")
end

test("what rustycop lacks comes back to this RuboCop, and ends there") do |dir|
  same(dir, "-f", "markdown", "a.rb")
  same(dir, "-f", "RuboCop::Formatter::TapFormatter", "a.rb")
  same(dir, "--max-offenses-per-cop", "1", "a.rb")
end

test("RuboCop keeps what it does better") do |dir|
  same(dir, "-V", times: 0)
  same(dir, "--explain", "Style/Not", times: 0)
  same(dir, "--only", "Style/StringLiterals", "--diff", times: 0)
  same(dir, "--server-status", times: 0)
end

test("corrections") do |dir|
  code = "x = [ 1 ]\ny = \"1\"  \n"
  [["-a"], ["-A", "-f", "json"], ["-x"], ["--autocorrect", "--only", "Style/StringLiterals"]].each do |args|
    texts = ["off", ""].map do |takeover|
      File.write("#{dir}/a.rb", code)
      result = rubocop(dir, *args, "a.rb", RUSTYCOP_TAKEOVER: takeover)
      result[0] = JSON.parse(result[0])["files"] if args.include?("json")
      [result, File.read("#{dir}/a.rb")]
    end
    equal(*texts)
    equal(false, texts.last.last == code)
    equal([args, 1], [args, starts(dir)])
    File.delete("#{dir}/starts")
  end
  same(dir, "-a", "--stdin", "b.rb", stdin: code)
end

test("as overcommit calls it, and guard") do |dir|
  same(dir, "--format=emacs", "--force-exclusion", "--display-cop-names", "a.rb", "ok.rb")
  same(dir, "--format", "progress", "--format", "json", "--out", "out.json", "--force-exclusion", "a.rb")
  equal(1, JSON.parse(File.read("#{dir}/out.json"))["summary"]["inspected_file_count"])
end

test("stdin") { |dir| same(dir, "-f", "emacs", "--stdin", "b.rb", stdin: "x = 1\n") }

test("JSON says which Ruby, and that rustycop ran") do |dir|
  theirs, ours = [["RUSTYCOP_TAKEOVER", "off"], ["RUBOCOP_CACHE_ROOT", "#{dir}/other"]].map do |name, value|
    JSON.parse(rubocop(dir, "-f", "json", name.to_sym => value).first)
  end
  equal(true, ours["metadata"].delete("rustycop_version") != nil)
  equal(theirs, ours)
end

in_config = { ".rubocop" => nil, ".rubocop.yml" => "require: rustycop/takeover\n#{CONFIG}" }
test("from .rubocop.yml, in a directory above too", in_config) do |dir|
  Dir.mkdir("#{dir}/.rubocop") # As in Mastodon.
  same(dir, "-f", "emacs")
  Dir.mkdir("#{dir}/sub")
  File.write("#{dir}/sub/b.rb", "x = 1\n")
  same(dir, "-f", "simple", chdir: "#{dir}/sub")
  # RuboCop has read it by then.
  same(dir, "-f", "emacs", "--stdin", "b.rb", stdin: "x = 1\n", times: 0)
end

test("from RUBOCOP_OPTS, for one person", ".rubocop" => nil) do |dir|
  same(dir, RUBOCOP_OPTS: "--require rustycop/takeover")
end

test("rustycop itself ignores it, and RuboCop that it starts does not hand over") do |dir|
  _, err, status = run(dir, "#{dir}/program", "-f", "tap", "a.rb", RUSTYCOP_RUBOCOP: "bundle exec rubocop")
  raise err if err.include?("rustycop/takeover")

  equal([1, 1], [status, starts(dir)])
end

test("without the program, RuboCop runs and says why, once") do |dir|
  expected = rubocop(dir, RUSTYCOP_TAKEOVER: "off").values_at(0, 2)
  out, err, status = rubocop(dir, RUSTYCOP_PROGRAM: "dummy")
  equal([expected, "rustycop: RuboCop runs, because #{dir}/dummy is missing.\n"], [[out, status], err])
  out, err, status = rubocop(dir, RUSTYCOP_PROGRAM: "a.rb")
  equal([expected, 1], [[out, status], err.scan("because #{dir}/a.rb can't").size])
end

test("a program that doesn't know of the takeover gets RuboCop, not itself again") do |dir|
  File.write("#{dir}/old", "#!/bin/sh\necho >> starts\n[ $(wc -l < starts) -lt 5 ] && exec bundle exec rubocop \"$@\"\n")
  File.chmod(0o755, "#{dir}/old")
  out, _, status = rubocop(dir, "a.rb", RUSTYCOP_PROGRAM: "#{dir}/old")
  equal([1, 1, true], [starts(dir), status, out.include?("1 file inspected")])
end

test("a program that only uses RuboCop keeps it") do |dir|
  File.write("#{dir}/tool.rb", 'require "rubocop"; exit RuboCop::CLI.new.run(["a.rb"])')
  _, err, status = run(dir, "bundle", "exec", "ruby", "tool.rb")
  equal([1, "", 0], [status, err, starts(dir)])
end

test("a server keeps running RuboCop") do |dir|
  rubocop(dir, "--start-server")
  _, _, status = rubocop(dir, "a.rb")
  equal([1, 0], [status, starts(dir)])
ensure
  rubocop(dir, "--stop-server")
end

# `rubocop _1.87.0_` runs that version.
{ "1.93.0" => nil, "1.91.0" => "needs `bundle exec rubocop` for version 1.91.0",
  "1.87.0" => "doesn't know version 1.87.0" }.each do |version, why|
  test("#{version} without a bundle") do |dir|
    out, err, status = run(dir, "rubocop", "_#{version}_", "a.rb", bundle: false)
    next :skip if err.include?("can't find gem rubocop")

    equal([1, why ? 0 : 1], [status, starts(dir)])
    equal("rustycop: RuboCop runs, because rustycop #{why}.\n", err) if why
    equal(true, out.include?("1 file inspected"))
  end
end

ARGV.drop(1).each do |gemfile|
  lock = File.read("#{gemfile}.lock")
  test("#{lock[/^    rubocop \((.*)\)/, 1]} in its bundle") do |dir|
    %w[Gemfile Gemfile.lock].zip([File.read(gemfile), lock]) { |name, text| File.write("#{dir}/#{name}", text) }
    bundle = { BUNDLE_GEMFILE: "#{dir}/Gemfile", BUNDLE_PATH: ENV.fetch("BUNDLE_PATH"), bundle: false }
    same(dir, **bundle)
    same(dir, **bundle)
    same(dir, "-f", "emacs", "--only", "Lint/UselessAssignment", "a.rb", **bundle)
    same(dir, "-f", "tap", "a.rb", **bundle)
    same(dir, "-f", "emacs", "--stdin", "b.rb", stdin: "x = 1\n", **bundle)
    same(dir, "--only", "Style/StringLiterals", "-a", times: 0, **bundle)
    theirs, ours = %w[off on].map do |takeover|
      JSON.parse(rubocop(dir, "-f", "json", "a.rb", RUSTYCOP_TAKEOVER: takeover, **bundle,
                         RUBOCOP_CACHE_ROOT: "#{dir}/json-#{takeover}").first)
    end
    ours["metadata"].delete("rustycop_version")
    equal(theirs, ours)
  end
end

exit($failed ? 1 : 0)
