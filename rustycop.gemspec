# frozen_string_literal: true

require_relative "lib/rustycop/version"

Gem::Specification.new do |s|
  s.name        = "rustycop"
  s.version     = Rustycop::VERSION
  s.authors     = ["Daniel Pepper"]
  s.summary     = "A very fast RuboCop replacement"
  s.description = "Runs RuboCop's cops natively, and everything else through your project's own RuboCop."
  s.homepage    = "https://github.com/dpep/rustycop"
  s.license     = "MIT"
  s.metadata    = { "rubygems_mfa_required" => "true" }

  s.files       = Dir["lib/**/*.rb", "exe/*", "ext/**/*.rb", "README.md", "CHANGELOG.md", "LICENSE.txt", "NOTICE.md"]
  s.bindir      = "exe"
  s.executables = ["rustycop"]
  s.required_ruby_version = ">= 2.7"

  # script/gem/build.sh names the platform that it has built the program for.
  if (platform = ENV["RUSTYCOP_PLATFORM"])
    s.platform = platform
    s.files   += ["libexec/bin/rustycop"]
    # Before that, RubyGems doesn't tell musl from gnu.
    s.required_rubygems_version = ">= 3.3.22" if platform.include?("linux")
  else
    s.extensions = ["ext/rustycop/extconf.rb"]
  end
end
