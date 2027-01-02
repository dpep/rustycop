#--- {"source": "a.reduce { }"}
#--- {"source": "a.reduce { |b| }"}
#--- {"source": "a.reduce { |b, c| }"}
#--- {"source": "a.reduce { |*b| }"}
#--- {"source": "a.reduce { |b, *| }"}
#--- {"source": "a.reduce { |b,| }"}
#--- {"source": "a.reduce { |(b, c)| }"}
#--- {"source": "a.reduce { |(b, c), d| }"}
#--- {"source": "a.reduce { |b = 1, c| }"}
#--- {"source": "a.reduce { |b; c| }"}
#--- {"source": "a.reduce { |b, c:| }"}
#--- {"source": "a.reduce { |b, &c| }"}
#--- {"source": "a.reduce { _1 }"}
#--- {"source": "a.reduce { _2 }"}
#--- {"source": "a.reduce { it }"}
#--- {"source": "reduce { |a| }"}
#--- {"source": "a&.inject { |b| }"}
#--- {"source": "a.reduce(1) do |b|\nend"}
#--- {"source": "a.sort { |b, **c| }"}
#--- {"source": "a.b { |c| }", "config": {"Methods": {"b": 3}}}
#--- {"source": "a.b { |c, d| }", "config": {"Methods": {"b": 3}}}
#--- {"source": "a.reduce { }", "config": {"Methods": {"b": 3}}}
