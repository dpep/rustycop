#--- {"source": "Gem::Specification.new do |s|\n  RUBY_VERSION\n  ::RUBY_VERSION\n  Ruby::VERSION\n  ::Ruby::VERSION\n  A::RUBY_VERSION\n  VERSION\nend\n"}
#--- {"source": "RUBY_VERSION\nGem::Specification.new do |s, a|\nend\n"}
#--- {"source": "::Gem::Specification.new { |s| }\nRUBY_VERSION > 'é'\n"}
