#--- {"source": "a.max_by { |b| b }"}
#--- {"source": "a.min_by do |b| b end"}
#--- {"source": "a.minmax_by { |b| b }"}
#--- {"source": "a.max_by { |b| c }"}
#--- {"source": "a.max_by { |b, c| b }"}
#--- {"source": "a.max_by { |b,| b }"}
#--- {"source": "a.max_by { |*b| b }"}
#--- {"source": "a.max_by { |(b)| b }"}
#--- {"source": "a.max_by { |b; c| b }"}
#--- {"source": "a.max_by { _1 }"}
#--- {"source": "a.max_by { _2 }"}
#--- {"source": "a.max_by { it }"}
#--- {"source": "a.max_by { _1; _1 }"}
#--- {"source": "max_by { |b| b }"}
#--- {"source": "a&.max_by(1) { |b| b }"}
#--- {"source": "a.max_by 1 do |b| b end"}
#--- {"source": "a.max_by { |b| b }.c"}
#--- {"source": "a.max_by { |b|\n  b # c\n}"}
#--- {"source": "a.max_by { |é| é }"}
#--- {"source": "a.max_by { |b = 1| b }"}
#--- {"source": "a.max_by { it() }"}
#--- {"source": "b = 1; a.max_by { || b }"}
#--- {"source": "a.max_by { |b| (b) }"}
