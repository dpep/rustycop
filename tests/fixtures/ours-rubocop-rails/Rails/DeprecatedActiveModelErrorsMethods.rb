#---
a.errors[:b] << 'c'
a.errors[:b].clear
a.errors[:b] = []
a.errors[:b] += []
a.errors[:b] ||= []
a.errors[:b].push(1).b
a.errors[:b].concat [1]
a.errors[:b].map! { |c| c }
a.errors[:b].map { |c| c }
a.errors[:b, 1] << 1
a.errors[:b].<<(1, 2)
a.errors[:b] << a
  .b
@a.errors[:b] << 1
@@a.errors[:b] << 1
$a.errors[:b] << 1
A.errors[:b] << 1
self.errors[:b] << 1
a&.errors[:b] << 1
a.errors&.[](:b) << 1
a.errors[:b]&.push(1)
errors[:b] << 1
a.errors(1)[:b] << 1
a = 1
a.errors[:b] << 1
a.b {}.errors[:b] << 1
a.errors.messages[:b] << 'c'
a.errors.messages[:b].clear
a.errors.messages[:b] = 1
a.errors.messages(1)[:b] = 1
a.errors.details[:b] << 'c'
a.errors.details[:b].clear
a.errors.details[:b].push({})
a.errors.details[:b] = 1
a.errors.messages << 1
a.errors.messages.keys
a.errors.details.clear
a.errors << 1
a.errors.clear
a.errors.keys
a.errors.keys.b
a.errors.keys { b }
a.errors.keys(1)
a.errors&.keys
a.errors.values
a.errors.to_h
a.errors.to_h { b }
a.errors.to_xml
a.errors.to_xml(1)
a.errors.add(:b, 1)
a.errors[:b]
a.errors[:b].errors[:c] << 1
a.errors[a.errors[:b] << 1] << 2
a.errors[a.errors.keys]
a.errors[:b] << <<~C
  c
C
a.errors[:b] <<
  1
#--- {"file": "app/models/a.rb"}
errors[:b] << 'c'
errors[:b].clear
errors[:b] = 1
errors.keys
errors.messages[:b] << 1
errors.details[:b] << 1
errors(1).keys
errors&.keys
#--- {"others": {"AllCops": {"TargetRailsVersion": 6.0}}}
a.errors.keys
a.errors.values
a.errors.to_h
a.errors.to_xml
a.errors[:b] << 1
a.errors[:b] = 1
#--- {"others": {"AllCops": {"TargetRailsVersion": 6.1}}}
a.errors.keys
a.errors.to_xml
