#--- {"source": "Array.new([])"}
#--- {"source": "Array.new([1, 2])"}
#--- {"source": "::Array.new([1])"}
#--- {"source": "A::Array.new([1])"}
#--- {"source": "Array.new"}
#--- {"source": "Array.new(a)"}
#--- {"source": "Array.new([1], 2)"}
#--- {"source": "Array.new([1]) { }"}
#--- {"source": "Array.new([1], &a)"}
#--- {"source": "Array&.new([1])"}
#--- {"source": "Array[]"}
#--- {"source": "Array[1, 2]"}
#--- {"source": "Array[1, 2].a"}
#--- {"source": "Array.[](1)"}
#--- {"source": "Array&.[](1)"}
#--- {"source": "Array [1]"}
#--- {"source": "Array([1])"}
#--- {"source": "Array(a)"}
#--- {"source": "Array([1], 2)"}
#--- {"source": "Array()"}
#--- {"source": "a.Array([1])"}
#--- {"source": "Array [1].a"}
#--- {"source": "Array.new [1]"}
#--- {"source": "Array.new(%w[a b])"}
#--- {"source": "Array.new(*[1])"}
#--- {"source": "Array.new(\n  [1]\n)"}
#--- {"source": "Array.new( # a\n  [1]\n)"}
#--- {"source": "Array.new([\n  1 # a\n])"}
#--- {"source": "Array.new([1] # a\n)"}
#--- {"source": "Array([<<~A]\n  a\nA\n)"}
#--- {"source": "Array([<<~A])\n  a\nA"}
#--- {"source": "Array.new([\n  \"a\"\n])"}
#--- {"source": "a(<<~A, Array([1]\n  a\nA\n))"}
#--- {"source": "Array.new([Array.new([1])])"}
#--- {"source": "Array[\n  Array([1])\n]"}
#--- {"source": "Array\n  .new([1])"}
#--- {"source": "Array::new([1])"}
#--- {"source": "Array[1] = 2"}
#--- {"source": "Array[1] += 2"}
#--- {"source": "Array[Array, Array[1]]\nArray.new(Array)\nArray.new([Array([Array])])\nArray&.new([])\n::Array.[](1)\nA::Array[1]\n"}
