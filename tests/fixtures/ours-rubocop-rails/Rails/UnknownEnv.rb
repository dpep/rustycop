#---
Rails.env.test?
Rails.env.tset?
Rails.env.proudction?
Rails.env.staging?
Rails.env.local?
Rails.env.tset?(1)
Rails.env&.tset?
Rails&.env.tset?
Rails.env(1).tset?
::Rails.env.developpment?
A::Rails.env.tset?
Rails.env.present?
Rails.env.a
!Rails.env.tset?
Rails.env.tset? { a }
Rails.env == 'tset'
Rails.env == 'test'
Rails.env === 'devel'
Rails.env != 'prod'
Rails.env != "prod#{a}"
'prod' == Rails.env
'production' === Rails.env
Rails.env == :prod
Rails.env.==('prod', 1)
Rails.env&.==('prod')
Rails.env == 'local'
Rails.env == ''
Rails.env == 'test?'
Rails.env == 'tset?'
Rails.env == 'TEST'
Rails.env == 'a
b'
Rails.env.eql?('prod')
Rails.env == Rails.env
%w[a].include?(Rails.env)
#---
case Rails.env
when 'tset' then 1
when 'test', 'prod' then 2
when 'local', :a, *b, "c#{d}"
  'e'
when 'a' 'b' then 1
else 'f'
end
case ::Rails.env
when <<~A then 1
  a
A
end
case Rails.env.to_s
when 'tset' then 1
end
case
when Rails.env == 'tset' then 1
end
case Rails.env
in 'tset' then 1
end
#--- {"others": {"AllCops": {"TargetRailsVersion": 7.1}}}
Rails.env.local?
Rails.env.locla?
Rails.env == 'local'
case Rails.env
when 'local' then 1
end
#--- {"others": {"AllCops": {"TargetRailsVersion": 7.0}}}
Rails.env.local?
#--- {"config": {"Environments": ["staging", "test", "text", "tesr", "qa", "Production"]}}
Rails.env.tes?
Rails.env.stagin?
Rails.env.stgaing?
Rails.env.q?
Rails.env.aq?
Rails.env.production?
Rails.env == 'tesst'
Rails.env.development?
#--- {"config": {"Environments": []}}
Rails.env.test?
