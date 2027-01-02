#--- {"source": "a.sort.first\na.sort[-1]\na.sort.at(0)\na.sort.slice(-1)\na.sort.first(1)\na.sort[1]\na.sort_by(&:b).last\na.sort_by { |x| x }.first\na.sort { |x, y| y <=> x }.last\na.sort_by(1, 2).first\na.sort(1).first\na&.sort&.first\nsort.first\n"}
#--- {"source": "a.sort\n  .first\n"}
#--- {"source": "a.sort # c\n  .first\n"}
#--- {"source": "a.sort # c\n  .first + 1\n"}
#--- {"source": "a.sort # c\n  .first || 1\n"}
#--- {"source": "a.sort\n  .first || b\n"}
#--- {"source": "a.sort_by do |x|\n  x\nend.last && b\n"}
#--- {"source": "b.sort { a.sort }.first\na.sort { _1 }.first\na.sort_by { it }.last\n"}
#--- {"source": "foo(a.sort # c\n  .first)\nbar [a.sort # c\n  .last]\n"}
