#--- {"source": "Gem::Specification.new do |s|\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = {}\n  a\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = { \"a\" => 1, **b }\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = { a: { rubygems_mfa_required: \"false\" } }\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata[\"a\"] = 1\n  s.metadata[:b] = 2\n  c\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata[:rubygems_mfa_required] = true\n  s.metadata[\"rubygems_mfa_required\"] = \"true\"\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = a\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = \"a\"\nend\n", "file": "a.gemspec"}
#--- {"source": "foo do\n  Gem::Specification.new do |s|\n    s.a = 1\n  end\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata[\"rubygems_mfa_required\"] = \"true\"\nend\nGem::Specification.new { |t| }\n", "file": "a.gemspec"}
#--- {"source": "foo do\n  Gem::Specification.new { |s| }\n  Gem::Specification.new { |t| t.metadata[\"a\"] = 1 }\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = { **a }\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do |s|\nend.a() { }\n", "file": "a.gemspec"}
#--- {"source": "foo do\nGem::Specification.new do |a|\nend\nend.new do\nend\n", "file": "a.gemspec"}
