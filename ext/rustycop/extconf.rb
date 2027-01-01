# frozen_string_literal: true

require_relative "../../lib/rustycop/version"

cargo = ENV.fetch("CARGO", "cargo")
unless system(cargo, "--version", out: File::NULL, err: File::NULL)
  abort "rustycop is built when it is installed, which needs Rust: https://rustup.rs"
end

# RUSTYCOP_CRATE builds a checkout, for tests and before a release.
crate = ENV["RUSTYCOP_CRATE"]
source = crate ? ["--path", crate] : ["rustycop", "--version", "=#{Rustycop::VERSION}"]
root = File.expand_path("../../libexec", __dir__)
command = [cargo, "install", *source, "--locked", "--force", "--root", root, "--target-dir", "target"]

File.write("Makefile", <<~MAKE)
  all:
  \t#{command.map { |word| "'#{word}'" }.join(" ")}
  \trm -rf target

  install clean:
MAKE
