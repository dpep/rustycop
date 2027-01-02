#--- {"source": "a.count > 0\na.count.positive?\na.count != 0\na.count.zero?\na.count == 0\na.count == 1\na.count > 1\na.count >= 1\n"}
#--- {"source": "a.count { }.positive?\na.count { _1 } > 0\na.count { it } != 0\na.count(&b).zero?\na.count(&:b) == 0\na.count(&b) == 1\na.count { } > 1\na.count(&b) < 1\n"}
#--- {"source": "a.count.positive?.b\na.count > 0 && b\n(a.count > 0).b\na.count.!=(0).b\na.count.positive? == b\na.count.zero?.b\n!a.count.positive?\na&.count&.positive?\na&.count.positive?\n"}
#--- {"source": "count > 0\ncount { } > 0\na.count(1) > 0\na.count(1) { } > 0\na.count(1, &b) > 0\na.count.positive?(1)\na.count.>(0, 1)\na.count > 0.0\na.count > a.count\na.count\n  .positive?\na.count { b.count > 0 } > 0\na.count   ==\n  0\n(a.count { }) > 0\n"}
#--- {"source": "def a(&) = b.count(&) > 0\n"}
#--- {"source": "a.count { } > 1\na.count(&b) > 1\na.count > 1\n", "others": {"AllCops": {"ActiveSupportExtensionsEnabled": true}}}
