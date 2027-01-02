#--- {"source": "Gem::Specification.new do |s|\n  s.metadata = {}\n  s.metadata[\"a\"] = 1\n  s.metadata[b] = 1\n  s.a[:b] = 1\n  t.metadata[\"a\"] = 1\n  s.metadata[\"a\"] ||= 1\n  s.a == 1\n  s[:a] = 1\n  s[][:a] = 1\n  s&.a = 1\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do\n  _1.a = 1\n  _1.a[1] = 2\nend\n", "file": "a.gemspec"}
#--- {"source": "Gem::Specification.new do\n  it.a = 1\n  it.a[\"b\"] = 2\nend\nit = 1\nit.b = 1\n", "file": "a.gemspec"}
