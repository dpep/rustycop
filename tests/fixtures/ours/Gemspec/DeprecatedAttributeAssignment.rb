#--- {"source": "Gem::Specification.new do |s|\n  s.date = 1\n  s.test_files = 1\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.test_files += 1 # a\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.date += 1\n  s.date ||= 1\n  s.date\n  t.date = 1\n  a += 1\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s| s.rubygems_version = 1 end\n", "file": "a.gemspec"}
#--- {"source": "::Gem::Specification.new { |(a, b), c| a.date = 1 }\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.specification_version = [\n    1\n  ]\nend\nGem::Specification.new(1) do |s|\n  s.date = 1\nend\nGem::Specification.new do\n  _1.date = 1\nend\n", "file": "a.gemspec"}
#--- {"source": "foo do\n  Gem::Specification.new do |s|\n    s.x = (s.date = 1)\n  end\nend\n", "file": "a.gemspec"}
