# U135 request-scoped probe observations

| Request | A | B | B1 − A1 | B2 − A2 |
|---|---:|---:|---:|---:|
| providers.first | 2151.649 | 1377.644 | -309.548 | -1238.462 |
| providers.again | 241.561 | 260.027 | -3.295 | +40.226 |
| providers.commit | 310.287 | 262.890 | -45.954 | -48.840 |
| consumer.first | 4004.052 | 3594.202 | -291.454 | -528.247 |
| consumer.again | 2159.287 | 1653.848 | -820.630 | -190.249 |
| consumer.commit | 2836.339 | 2771.971 | -409.748 | +281.012 |
| reopen.first | 2154.424 | 2013.385 | -340.469 | +58.391 |
| reopen.again | 2205.070 | 1858.339 | -354.508 | -338.954 |
| reopen.commit | 3724.514 | 3323.418 | -590.870 | -211.321 |
| changed.first | 926.058 | 1074.339 | +180.330 | +116.231 |
| changed.again | 326.910 | 383.119 | +26.253 | +86.165 |
| changed.commit | 717.342 | 735.484 | +116.380 | -80.095 |
| repin.first | 2217.940 | 1915.730 | -428.472 | -175.949 |
| repin.again | 2269.474 | 1901.256 | -167.988 | -568.448 |
| repin.commit | 3004.425 | 3032.237 | -97.795 | +153.420 |
| clean0.leaves | 69.842 | 78.234 | +13.690 | +3.094 |
| clean0.client | 4272.351 | 5008.434 | +780.457 | +691.710 |
| clean0.first | 4240.035 | 3819.504 | -294.769 | -546.294 |
| clean0.again | 2434.664 | 1987.092 | -401.504 | -493.641 |
| clean0.commit | 3737.732 | 3233.276 | -757.632 | -251.279 |
| clean1.leaves | 70.250 | 85.296 | +22.307 | +7.785 |
| clean1.client | 4149.210 | 4600.015 | +248.873 | +652.739 |
| clean1.first | 4180.878 | 3986.319 | +140.267 | -529.383 |
| clean1.again | 2298.454 | 1742.258 | -538.630 | -573.762 |
| clean1.commit | 3585.352 | 3501.268 | +56.823 | -224.992 |
| generated | 728.431 | 626.153 | -278.859 | +74.303 |
| replayed | 58.823 | 63.260 | +4.042 | +4.831 |
| commit | 91.728 | 96.953 | +3.685 | +6.766 |
| wide.first | 6748.173 | 3684.325 | -2925.877 | -3201.820 |
| wide.again | 4160.567 | 1946.195 | -1610.951 | -2817.794 |
| wide.commit | 4697.433 | 2936.730 | -1704.528 | -1816.879 |
| Ordinary total | 58288.100 | 54199.586 | -4267.885 | -3909.143 |
| Ordinary largest sampled RSS (KiB) | 117200.000 | 117578.000 | +648.000 | +108.000 |
| Ordinary Boogie version count | 55.000 | 25.000 | -30.000 | -30.000 |
| Wide total | 15606.174 | 8567.249 | -6241.357 | -7836.493 |
| Wide largest sampled RSS (KiB) | 110044.000 | 110712.000 | +748.000 | +588.000 |
| Wide Boogie version count | 27.000 | 3.000 | -24.000 | -24.000 |
| Certificate total | 878.982 | 786.366 | -271.132 | +85.899 |
| Certificate largest sampled RSS (KiB) | 61908.000 | 61484.000 | -424.000 | -424.000 |

| Nested interval | A | B | B1 − A1 | B2 − A2 |
|---|---:|---:|---:|---:|
| providers.again Boogie version | 185.679 | 198.556 | -9.607 | +35.361 |
| providers.again validate Boogie probe inputs | 0.000 | 6.216 | +6.795 | +5.636 |
| providers.again Z3 version | 5.831 | 5.832 | -0.155 | +0.157 |
| providers.again fingerprint Boogie toolchain | 7.397 | 8.057 | +0.919 | +0.401 |
| providers.again derive Boogie keys and restore receipts | 0.684 | 0.582 | -0.134 | -0.070 |
| consumer.first Boogie version | 619.326 | 175.088 | -418.672 | -469.803 |
| consumer.first validate Boogie probe inputs | 0.000 | 13.078 | +15.300 | +10.856 |
| consumer.first Z3 version | 16.696 | 23.057 | +5.875 | +6.847 |
| consumer.first fingerprint Boogie toolchain | 26.306 | 22.969 | +1.141 | -7.814 |
| consumer.first derive Boogie keys and restore receipts | 24.506 | 25.474 | +5.229 | -3.292 |
| consumer.first workspace obligations | 194.662 | 249.253 | +119.855 | -10.672 |
| consumer.first Boogie function obligations | 8.029 | 7.364 | +2.753 | -4.084 |
| consumer.first Boogie and Z3 | 1741.427 | 1701.329 | -158.814 | +78.619 |
| consumer.again Boogie version | 618.374 | 172.268 | -384.812 | -507.401 |
| consumer.again validate Boogie probe inputs | 0.000 | 12.036 | +11.199 | +12.874 |
| consumer.again Z3 version | 19.853 | 17.420 | -0.312 | -4.554 |
| consumer.again fingerprint Boogie toolchain | 67.756 | 22.467 | -87.644 | -2.933 |
| consumer.again derive Boogie keys and restore receipts | 29.492 | 28.287 | -4.647 | +2.237 |
| consumer.commit Boogie version | 669.731 | 207.385 | -523.981 | -400.711 |
| consumer.commit validate Boogie probe inputs | 0.000 | 19.451 | +23.913 | +14.989 |
| consumer.commit Z3 version | 23.349 | 23.037 | -1.602 | +0.978 |
| consumer.commit fingerprint Boogie toolchain | 31.735 | 22.598 | -17.282 | -0.992 |
| consumer.commit derive Boogie keys and restore receipts | 31.036 | 34.771 | +3.918 | +3.554 |
| repin.first Boogie version | 570.451 | 246.220 | -372.946 | -275.515 |
| repin.first validate Boogie probe inputs | 0.000 | 18.709 | +12.022 | +25.396 |
| repin.first Z3 version | 16.547 | 20.130 | +0.636 | +6.529 |
| repin.first fingerprint Boogie toolchain | 22.500 | 24.883 | -1.351 | +6.116 |
| repin.first derive Boogie keys and restore receipts | 26.335 | 31.303 | +4.446 | +5.491 |
| repin.first workspace obligations | 169.935 | 181.861 | -8.003 | +31.854 |
| repin.first Boogie function obligations | 5.867 | 6.703 | +0.241 | +1.430 |
| wide.first Boogie version | 2002.677 | 183.659 | -1685.696 | -1952.341 |
| wide.first validate Boogie probe inputs | 0.000 | 31.719 | +25.467 | +37.972 |
| wide.first Z3 version | 76.999 | 63.885 | -18.270 | -7.958 |
| wide.first fingerprint Boogie toolchain | 120.901 | 69.702 | -65.485 | -36.915 |
| wide.first derive Boogie keys and restore receipts | 76.115 | 21.727 | -38.096 | -70.680 |
| wide.first workspace obligations | 314.995 | 165.162 | -89.243 | -210.423 |
| wide.first Boogie function obligations | 9.274 | 5.528 | -1.293 | -6.200 |
| wide.first Boogie and Z3 | 2005.571 | 1553.304 | -527.836 | -376.698 |
| wide.again Boogie version | 1996.322 | 203.972 | -1523.207 | -2061.493 |
| wide.again validate Boogie probe inputs | 0.000 | 26.533 | +28.151 | +24.916 |
| wide.again Z3 version | 62.592 | 50.634 | -3.375 | -20.540 |
| wide.again fingerprint Boogie toolchain | 103.510 | 64.731 | -6.426 | -71.132 |
| wide.again derive Boogie keys and restore receipts | 43.514 | 29.225 | -1.026 | -27.552 |
| wide.commit Boogie version | 1847.594 | 256.388 | -1435.346 | -1747.066 |
| wide.commit validate Boogie probe inputs | 0.000 | 31.801 | +28.969 | +34.633 |
| wide.commit Z3 version | 55.364 | 51.669 | -0.376 | -7.015 |
| wide.commit fingerprint Boogie toolchain | 78.513 | 60.021 | -12.639 | -24.344 |
| wide.commit derive Boogie keys and restore receipts | 38.284 | 30.925 | -8.284 | -6.435 |
