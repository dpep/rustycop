#--- {"source": "ERB.new(a, nil, '-')\nERB.new(a, nil, '-', 'b')\nERB.new(a, nil)\nERB.new(a, trim_mode: '-')\nERB.new(a, nil, '-', trim_mode: 'c')\nERB.new(a, 1, '-', eoutvar: 'd')\n::ERB.new(a, b, c, d)\nERB.new(a, *b)\nERB.new(a)\nFoo::ERB.new(a, nil)\nERB.new(a, nil, nil, 'x')\n"}
#--- {"source": "ERB.new(a, nil, '-')\n", "ruby": "2.5"}
