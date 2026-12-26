# U135 reachable graph stage observations

| Stage | A | B | Paired B − A |
|---|---:|---:|---:|
| providers.first | 1457.536 | 2200.028 | +742.491 |
| providers.again | 220.519 | 219.035 | -1.484 |
| providers.commit | 282.143 | 288.362 | +2.150 |
| consumer.first | 3815.720 | 4328.211 | +622.259 |
| consumer.again | 1919.740 | 2217.677 | +241.017 |
| consumer.commit | 2609.579 | 2835.045 | +211.010 |
| reopen.first | 2384.762 | 2414.033 | +136.950 |
| reopen.again | 2518.361 | 2494.479 | -61.164 |
| reopen.commit | 3633.322 | 3649.158 | +15.836 |
| changed.first | 982.703 | 981.122 | -1.581 |
| changed.again | 371.294 | 362.811 | -16.711 |
| changed.commit | 757.386 | 702.971 | -85.787 |
| repin.first | 2212.801 | 2354.715 | +141.914 |
| repin.again | 2193.689 | 2207.673 | +64.948 |
| repin.commit | 3689.848 | 3394.163 | -295.685 |
| clean0.leaves | 106.689 | 74.302 | -40.800 |
| clean0.client | 4876.740 | 4712.806 | -271.732 |
| clean0.first | 4353.331 | 4255.327 | -21.093 |
| clean0.again | 2428.388 | 2272.280 | -156.108 |
| clean0.commit | 3571.186 | 3603.515 | -400.807 |
| clean1.leaves | 75.527 | 77.595 | -4.572 |
| clean1.client | 4711.513 | 4679.047 | -49.880 |
| clean1.first | 4385.353 | 4172.060 | -213.293 |
| clean1.again | 2287.781 | 2140.724 | -147.057 |
| clean1.commit | 3654.665 | 3982.974 | -368.698 |
| All measured requests | 62148.691 | 59506.605 | +255.245 |
| Largest sampled daemon RSS (KiB) | 117660.000 | 117372.000 | -288.000 |
| named 60 rebuilds | 5272.481 | 1855.448 | -3417.033 |
| named RSS growth (KiB) | 2500.000 | 568.000 | -1932.000 |
| semantic 60 rebuilds | 1772.877 | 580.773 | -1069.399 |
| semantic RSS growth (KiB) | 4.000 | 4.000 | +0.000 |

| Stage and nested event | A | B | Paired B − A |
|---|---:|---:|---:|
| consumer.first generator/scalar obligations | 1.058 | 1.135 | +0.078 |
| consumer.first backend-detail/assemble Boogie obligations | 32.975 | 38.720 | +6.644 |
| consumer.first backend-detail/Boogie version | 528.574 | 677.454 | +93.476 |
| consumer.first backend-detail/Z3 version | 19.235 | 18.451 | -0.677 |
| consumer.first backend-detail/discover Boogie and .NET files | 4.444 | 7.546 | +3.102 |
| consumer.first backend-detail/fingerprint Boogie's loaded Z3 | 16.591 | 18.637 | +0.975 |
| consumer.first backend-detail/digest Boogie and .NET files | 7.813 | 8.344 | -0.875 |
| consumer.first backend-detail/fingerprint Boogie toolchain | 23.655 | 27.166 | -0.221 |
| consumer.first backend-detail/derive Boogie keys and restore receipts | 21.498 | 24.576 | +1.967 |
| consumer.first generator/workspace obligations | 180.874 | 190.164 | +0.158 |
| consumer.first generator/Boogie function obligations | 6.594 | 6.812 | +1.285 |
| consumer.first solver/Boogie and Z3 | 1547.935 | 1853.781 | +369.520 |
| consumer.first backend-detail/replay Boogie counterexamples | 11.179 | 15.441 | +4.013 |
| consumer.again backend-detail/Boogie version | 617.044 | 633.777 | +27.575 |
| consumer.again backend-detail/Z3 version | 20.734 | 17.101 | -2.432 |
| consumer.again backend-detail/discover Boogie and .NET files | 6.124 | 7.933 | +2.870 |
| consumer.again backend-detail/fingerprint Boogie's loaded Z3 | 14.291 | 13.894 | +0.749 |
| consumer.again backend-detail/digest Boogie and .NET files | 6.447 | 7.621 | +1.740 |
| consumer.again backend-detail/fingerprint Boogie toolchain | 29.972 | 33.391 | +6.095 |
| consumer.again backend-detail/derive Boogie keys and restore receipts | 30.250 | 33.278 | +3.028 |
| consumer.commit backend-detail/Boogie version | 630.912 | 598.683 | -32.692 |
| consumer.commit backend-detail/Z3 version | 19.018 | 16.723 | -2.886 |
| consumer.commit backend-detail/discover Boogie and .NET files | 6.246 | 3.035 | -1.735 |
| consumer.commit backend-detail/fingerprint Boogie's loaded Z3 | 13.492 | 12.187 | -1.033 |
| consumer.commit backend-detail/digest Boogie and .NET files | 6.197 | 4.683 | -0.566 |
| consumer.commit backend-detail/fingerprint Boogie toolchain | 28.289 | 21.908 | -3.620 |
| consumer.commit backend-detail/derive Boogie keys and restore receipts | 30.927 | 32.943 | +5.150 |
| repin.first generator/scalar obligations | 1.003 | 1.353 | +0.476 |
| repin.first generator/Boogie function obligations | 5.990 | 7.482 | +1.492 |
| repin.first backend-detail/assemble Boogie obligations | 29.832 | 36.228 | +5.972 |
| repin.first backend-detail/Boogie version | 615.474 | 566.258 | -87.903 |
| repin.first backend-detail/Z3 version | 17.423 | 18.037 | -0.942 |
| repin.first backend-detail/discover Boogie and .NET files | 3.642 | 3.707 | -0.020 |
| repin.first backend-detail/fingerprint Boogie's loaded Z3 | 12.979 | 13.136 | +0.663 |
| repin.first backend-detail/digest Boogie and .NET files | 5.472 | 5.576 | +0.740 |
| repin.first backend-detail/fingerprint Boogie toolchain | 25.725 | 28.273 | +1.607 |
| repin.first backend-detail/derive Boogie keys and restore receipts | 30.697 | 33.090 | +6.811 |
| repin.first generator/workspace obligations | 170.629 | 200.730 | +11.740 |
| clean0.first backend-detail/Boogie version | 647.313 | 650.950 | +1.330 |
| clean0.first backend-detail/Z3 version | 18.431 | 18.053 | +0.107 |
| clean0.first backend-detail/discover Boogie and .NET files | 5.491 | 4.971 | -0.028 |
| clean0.first backend-detail/fingerprint Boogie's loaded Z3 | 17.134 | 17.391 | +1.090 |
| clean0.first backend-detail/digest Boogie and .NET files | 9.133 | 8.128 | -0.149 |
| clean0.first backend-detail/fingerprint Boogie toolchain | 30.651 | 26.271 | -5.120 |
| clean0.first backend-detail/derive Boogie keys and restore receipts | 24.840 | 26.041 | +1.201 |
| clean0.first generator/workspace obligations | 175.671 | 173.505 | -2.143 |
| clean0.first generator/Boogie function obligations | 6.352 | 8.393 | +1.846 |
| clean0.first backend-detail/assemble Boogie obligations | 30.511 | 41.594 | +10.423 |
| clean0.first solver/Boogie and Z3 | 1826.902 | 1733.605 | -89.586 |
| clean0.first backend-detail/replay Boogie counterexamples | 13.349 | 9.793 | -0.997 |
