#--- {"source": "Set[1, 1]"}
#--- {"source": "Set[1, 2, 1, 1]"}
#--- {"source": "Set['a', \"a\"]"}
#--- {"source": "Set[:a, :a, 'a']"}
#--- {"source": "Set[a, a]"}
#--- {"source": "Set[a.b, a.b]"}
#--- {"source": "Set[@a, @a, $b, $b, @@c, @@c]"}
#--- {"source": "a = 1; Set[a, a]"}
#--- {"source": "Set[A, A, ::A, B::A]"}
#--- {"source": "Set[1, 1.0]"}
#--- {"source": "Set[0x1, 1]"}
#--- {"source": "::Set[1, 1]"}
#--- {"source": "A::Set[1, 1]"}
#--- {"source": "SortedSet[1, 1]"}
#--- {"source": "Set.new([1, 1])"}
#--- {"source": "Set.new([1, 1], 2)"}
#--- {"source": "Set.new([1, 1]) { |a| a }"}
#--- {"source": "Set.new(%w[a b a])"}
#--- {"source": "Set.new %i[a a]"}
#--- {"source": "[1, 1].to_set"}
#--- {"source": "[1, 1]&.to_set"}
#--- {"source": "[1, 1].to_set(1)"}
#--- {"source": "%w[a a].to_set { }"}
#--- {"source": "Set&.[](1, 1)"}
#--- {"source": "Set&.new([1, 1])"}
#--- {"source": "Set[[1], [1]]"}
#--- {"source": "Set[{a: 1}, {a: 1}]"}
#--- {"source": "Set[nil, nil, true, true]"}
#--- {"source": "Set[\"#{a}\", \"#{a}\"]"}
#--- {"source": "Set[1, # a\n  1]"}
#--- {"source": "Set[1, *a, 1]"}
#--- {"source": "Set[a, 1, a, 1]"}
#--- {"source": "Set[1,\n  2,\n  1\n]"}
#--- {"source": "Set[1]"}
#--- {"source": "Set[]"}
#--- {"source": "Set[/a/, /a/, /a/i]"}
#--- {"source": "Set[1..2, 1..2, (1..2)]"}
#--- {"source": "Set[1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 10, 2]"}
#--- {"source": "Set[<<~A, <<~B]\n  a\nA\n  a\nB"}
#--- {"source": "Set[-1, - 1]"}
#--- {"source": "Set[a: 1, a: 1]"}
#--- {"source": "set.to_set"}
#--- {"source": "Set.[](1, 1)"}
#--- {"source": "Set[(1), (1)]"}
#--- {"source": "Set[Set[1, 1], Set[1, 1]]\nSet[Set, Set]\nSet&.[](1, 1)\nA::Set[1, 1]\na(Set)[1, 1]\nSortedSet.new([::Set.new([a, a]), 1, 1])\n"}
