#--- {"source": "a = c.select { |d| d.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.reject { |d| d.e }\nb = c.select { |d| d.e }"}
#--- {"source": "a = c.filter(&:e)\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.reject { |d| d.e }\nb = c.find_all(&:e)"}
#--- {"source": "a = c.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a = c.select(&e)\nb = c.reject(&e)"}
#--- {"source": "a = c.select(&e)\nb = c.reject(&f)"}
#--- {"source": "a = c.select { |d| d.e }\nb = c.select { |d| !d.e }"}
#--- {"source": "a = c.select { |d| !d.e }\nb = c.select { |d| d.e }"}
#--- {"source": "a = c.reject { |d| d.e }\nb = c.reject { |d| !d.e }"}
#--- {"source": "a = c.reject { |d| !d.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.select { |d| !d.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.select { _1.e }\nb = c.reject { _1.e }"}
#--- {"source": "a = c.select { it.e }\nb = c.reject { it.e }"}
#--- {"source": "a = c.select { _1.e }\nb = c.select { !_1.e }"}
#--- {"source": "a = c.select { it.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "@a = c.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a = c.select(&:e)\nB = c.reject(&:e)"}
#--- {"source": "a.f = c.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a[1] = c.select(&:e)\nb[2] = c.reject(&:e)"}
#--- {"source": "a ||= c.select(&:e)\nb += c.reject(&:e)"}
#--- {"source": "a, f = c.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "c.select(&:e)\nc.reject(&:e)"}
#--- {"source": "a = c.select(&:e)\nc.reject(&:e)"}
#--- {"source": "select(&:e)\nreject(&:e)"}
#--- {"source": "a = c&.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a = c.select(1, &:e)\nb = c.reject(&:e)"}
#--- {"source": "a = c.select { |d| d.e(1) }\nb = c.reject(&:e)"}
#--- {"source": "a = c.select { |d, f| d.e }\nb = c.reject(&:e)"}
#--- {"source": "a = c.select { |d| d.e; f }\nb = c.reject { |d| d.e; f }"}
#--- {"source": "a = c.select { }\nb = c.reject { }"}
#--- {"source": "a = c.select { |d| }\nb = c.reject { |d| }"}
#--- {"source": "a = c.select { |d| d.e }\nb = c.reject { |f| f.e }"}
#--- {"source": "a = c.select { |d| d.e }\nb = f.reject { |d| d.e }"}
#--- {"source": "a = c.select do |d| d.e end\nb = c.reject do |d| d.e end"}
#--- {"source": "a = c.select { |d|\n  d.e\n}\nb = c.reject { |d|\n  d.e\n}"}
#--- {"source": "a = c.select(&:e).f\nb = c.reject(&:e)"}
#--- {"source": "a = c.map(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a = c.map { |d| d.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.select { |d| d.e }\nf\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.select { |d| d.e } # f\n\n  b = c.reject { |d| d.e }"}
#--- {"source": "a = c::select { |d| d.e }\nb = c.reject { |d| d.e }"}
#--- {"source": "a = c.select(&:e)\nb = c.select(&:e)"}
#--- {"source": "a = c.select { |d| d.e }\nb = c.select { |d| !!d.e }"}
#--- {"source": "a = c.select { |d| not d.e }\nb = c.select { |d| d.e }"}
#--- {"source": "a = é.select { |d| d.e }\nb = é.reject { |d| d.e }"}
#--- {"source": "a = c.select(&:e)\nb = c.reject(&'e')"}
#--- {"source": "a = d = c.select(&:e)\nb = c.reject(&:e)"}
#--- {"source": "a = ()\nb = c.reject(&:e)"}
#--- {"source": "a = c.select(&:e); b = c.reject(&:e); d = c.select(&:e)"}
#--- {"source": "(a = c.select(&:e); b = c.reject(&:e))"}
#--- {"source": "begin\n  a = c.select(&:e)\n  b = c.reject(&:e)\nend"}
#--- {"source": "def f(&)\n  a = c.select(&)\n  b = c.reject(&)\nend"}
#--- {"source": "def f(&)\n  a = c.select(&)\n  b = c.reject { |d| e }\nend"}
#--- {"source": "a = (b = c.select(&:e))\nd = c.reject(&:e)"}
