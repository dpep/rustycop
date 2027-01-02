#--- {"source": "a.concat([1, 2])\na.concat([1], [2, 3])\na.concat([])\na.concat([1], [])\na.concat(%w[a b])\na.concat(%i[a b], [c])\na.concat(%W[a#{b}])\na.concat(%w[a], %I[b#{c}])\na.concat([1], b)\na&.concat [1, 2]\na.concat *[1]\na.concat\nconcat([1])\na.concat([1]) { }\na.concat([1], &b)\n"}
#--- {"source": "a.concat([1],)\na.concat([1,],)\na.concat([1,])\na.concat([\n  1, # b\n  2\n])\na.concat([\n  1,\n  2 # b\n])\na.concat([\n  1,\n  2,\n], [3, ])\n"}
#--- {"source": "a.concat [\n  1,\n  2\n]\na.concat [1],\n         [2]\na.concat \\\n  [1]\n"}
#--- {"source": "a.concat([<<~A])\n  b\nA\na.concat([\n  <<~A\n    b\n  A\n])\n"}
#--- {"source": "a.concat(%w[a\n  b])\na.concat([ # b\n])\na.concat(%w[], [1])\na.concat([1], [\n  # b\n])\n"}
#--- {"source": "a.concat(%w[\"a \\n é #{b}])\na.concat(%i[a-b a? +])\na.concat([[1], [2]])\na.concat([*b, **c])\na.concat([a: 1])\n"}
